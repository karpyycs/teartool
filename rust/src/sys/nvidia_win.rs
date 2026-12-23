//! Applies an NVIDIA Profile Inspector `.nip` through the driver's own settings API (DRS).
#![allow(unsafe_code)]

use std::ffi::c_void;

use crate::sys::backup::{BackupJournal, find_profile, machine_dir};
use crate::sys::{live, wide};

pub const NO_PROFILE_HINT: &str =
    "No NVIDIA profile found. Put tear_nvidia_profile.nip in %APPDATA%\\Tear\\profiles";

type Status = i32;
type UnicodeString = [u16; 2048];

#[repr(C)]
pub struct NvDrsSettingV1 {
    pub version: u32,
    pub setting_name: [u16; 2048],
    pub setting_id: u32,
    /// 0 Dword, 1 Binary, 2 AnsiString, 3 WString.
    pub setting_type: u32,
    pub setting_location: u32,
    pub is_current_predefined: u32,
    pub is_predefined_valid: u32,
    pub predefined_value: [u8; 4100],
    /// Dword: LE at 0. Binary: length at 0, data at 4. Strings: null-terminated at 0.
    pub current_value: [u8; 4100],
}
const _: () = assert!(std::mem::size_of::<NvDrsSettingV1>() == 12320);
const SETTING_VERSION: u32 = 12320 | (1 << 16);

#[repr(C)]
struct NvDrsProfileV1 {
    version: u32,
    name: UnicodeString,
    gpu_support: u32,
    is_predefined: u32,
    app_count: u32,
    setting_count: u32,
}
const PROFILE_VERSION: u32 = std::mem::size_of::<NvDrsProfileV1>() as u32 | (1 << 16);

#[repr(C)]
struct NvDrsApplicationV1 {
    version: u32,
    is_predefined: u32,
    app_name: UnicodeString,
    friendly_name: UnicodeString,
    launcher: UnicodeString,
}
const APPLICATION_VERSION: u32 = std::mem::size_of::<NvDrsApplicationV1>() as u32 | (1 << 16);

/// Marker for the plain `repr(C)` integer structs above, for which all-zero bytes are valid.
///
/// # Safety
/// Implementors must contain nothing but integers and integer arrays.
unsafe trait Zeroable {}
// SAFETY: integers and integer arrays only.
unsafe impl Zeroable for NvDrsSettingV1 {}
// SAFETY: integers and integer arrays only.
unsafe impl Zeroable for NvDrsProfileV1 {}
// SAFETY: integers and integer arrays only.
unsafe impl Zeroable for NvDrsApplicationV1 {}

/// These structs are 4 to 12 KB, so they are zeroed on the heap and never on the stack.
fn zeroed<T: Zeroable>() -> Box<T> {
    // SAFETY: `Zeroable` guarantees all-zero bytes are a valid `T`.
    unsafe { Box::<T>::new_zeroed().assume_init() }
}

fn unicode(s: &str) -> Box<UnicodeString> {
    let mut out: Box<UnicodeString> = Box::new([0; 2048]);
    for (slot, unit) in out.iter_mut().take(2047).zip(s.encode_utf16()) {
        *slot = unit;
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NipValue {
    Dword(u32),
    Binary(Vec<u8>),
    AnsiString(String),
    WString(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NipProfile {
    pub name: String,
    pub executables: Vec<String>,
    pub settings: Vec<(u32, NipValue)>,
}

impl NipProfile {
    fn is_base(&self) -> bool {
        self.executables.is_empty() || self.name.eq_ignore_ascii_case("Base Profile")
    }
}

fn decode_text(raw: &[u8]) -> Result<String, String> {
    let utf16 = |bytes: &[u8], from: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|c| from([c[0], c[1]])).collect();
        String::from_utf16(&units).map_err(|_| "The profile is not valid UTF-16".to_string())
    };
    match raw {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] | rest => {
            String::from_utf8(rest.to_vec()).map_err(|_| "The profile is not valid UTF-8".to_string())
        }
    }
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// Contents of each `<tag>…</tag>`. `.nip` files never nest a tag in itself or use attributes.
fn elements<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some((_, after)) = rest.split_once(&open) {
        let Some((inner, next)) = after.split_once(&close) else { break };
        out.push(inner);
        rest = next;
    }
    out
}

fn element<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    elements(xml, tag).into_iter().next()
}

fn parse_u32(s: &str) -> Option<u32> {
    let s = s.trim();
    match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        // Inspector writes some values as signed.
        None => s.parse().ok().or_else(|| s.parse::<i32>().ok().map(|v| v as u32)),
    }
}

fn parse_hex_bytes(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    let digits: Vec<u32> = s
        .strip_prefix("0x")
        .unwrap_or(s)
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_digit(16))
        .collect::<Option<_>>()?;
    (digits.len() % 2 == 0).then(|| digits.chunks_exact(2).map(|d| (d[0] * 16 + d[1]) as u8).collect())
}

/// Parses a `.nip`. An entry that can't be understood fails the whole file: applying part of a
/// profile silently would be worse than applying none of it.
pub fn parse_nip_xml(raw: &[u8]) -> Result<Vec<NipProfile>, String> {
    let xml = decode_text(raw)?;
    let mut profiles = Vec::new();
    for body in elements(&xml, "Profile") {
        let name = unescape(element(body, "ProfileName").unwrap_or("").trim());
        let executables = element(body, "Executeables")
            .map(|e| elements(e, "string").into_iter().map(|s| unescape(s.trim())).collect())
            .unwrap_or_default();
        let mut settings = Vec::new();
        for s in elements(body, "ProfileSetting") {
            let bad = |what: &str| format!("Profile \"{name}\" has a setting with a bad {what}");
            let id = element(s, "SettingID").and_then(parse_u32).ok_or_else(|| bad("ID"))?;
            let value = unescape(element(s, "SettingValue").unwrap_or(""));
            let value = match element(s, "ValueType").unwrap_or("Dword").trim() {
                "Dword" => NipValue::Dword(parse_u32(&value).ok_or_else(|| bad("number"))?),
                "Binary" => NipValue::Binary(
                    parse_hex_bytes(&value).filter(|b| b.len() <= 4096).ok_or_else(|| bad("binary value"))?,
                ),
                "AnsiString" => NipValue::AnsiString(value),
                "String" => NipValue::WString(value),
                other => return Err(bad(&format!("type ({other})"))),
            };
            settings.push((id, value));
        }
        profiles.push(NipProfile { name, executables, settings });
    }
    if profiles.is_empty() { Err("The .nip file has no profiles".into()) } else { Ok(profiles) }
}

fn encode_setting(id: u32, value: &NipValue) -> Box<NvDrsSettingV1> {
    let mut s = zeroed::<NvDrsSettingV1>();
    s.version = SETTING_VERSION;
    s.setting_id = id;
    let (kind, bytes): (u32, Vec<u8>) = match value {
        NipValue::Dword(v) => (0, v.to_le_bytes().to_vec()),
        NipValue::Binary(b) => (1, (b.len() as u32).to_le_bytes().iter().chain(b).copied().collect()),
        // At least one byte pair stays zero, so strings are always terminated.
        NipValue::AnsiString(t) => (2, t.bytes().take(4095).collect()),
        NipValue::WString(t) => (3, t.encode_utf16().take(2047).flat_map(u16::to_le_bytes).collect()),
    };
    s.setting_type = kind;
    s.current_value[..bytes.len()].copy_from_slice(&bytes);
    s
}

fn nip_bytes() -> Option<Vec<u8>> {
    if let Some(bytes) = find_profile("tear_nvidia_profile.nip") {
        return Some(bytes);
    }
    #[cfg(has_embedded_nvidia_profile)]
    return Some(include_bytes!("../../assets/profiles/tear_nvidia_profile.nip").to_vec());
    #[cfg(not(has_embedded_nvidia_profile))]
    None
}

type Handle = *mut c_void;

/// A DRS session. Drop always destroys it and unloads NVAPI, whatever failed in between.
struct Drs {
    query: unsafe extern "C" fn(u32) -> *const c_void,
    session: Handle,
}

/// Calls an NVAPI function by interface ID with the documented argument types.
macro_rules! nv {
    ($drs:expr, $id:literal, ($($t:ty),*), $($arg:expr),*) => {{
        let f = ($drs.query)($id);
        if f.is_null() {
            Err("This NVIDIA driver is too old for profile support".to_string())
        } else {
            let f: unsafe extern "C" fn($($t),*) -> Status = std::mem::transmute(f);
            match f($($arg),*) {
                0 => Ok(()),
                code => Err($drs.describe(code)),
            }
        }
    }};
}

impl Drop for Drs {
    fn drop(&mut self) {
        // SAFETY: the session (if any) belongs to this value; both calls tolerate being last.
        unsafe {
            if !self.session.is_null() {
                let _ = nv!(self, 0xDAD9_CFF8, (Handle), self.session);
            }
            let _ = nv!(self, 0xD22B_DD7E, (),);
        }
    }
}

impl Drs {
    fn open() -> Result<Self, String> {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        // SAFETY: documented NVAPI startup: resolve, initialize, create a session, load settings.
        unsafe {
            let lib = LoadLibraryW(wide("nvapi64.dll").as_ptr());
            if lib.is_null() {
                return Err("No NVIDIA GPU driver detected".into());
            }
            let query = GetProcAddress(lib, c"nvapi_QueryInterface".as_ptr().cast())
                .ok_or("No NVIDIA GPU driver detected")?;
            let query: unsafe extern "C" fn(u32) -> *const c_void = std::mem::transmute(query);
            let mut drs = Self { query, session: std::ptr::null_mut() };
            nv!(drs, 0x0150_E828, (),).map_err(|_| "No NVIDIA GPU detected".to_string())?;
            let mut session: Handle = std::ptr::null_mut();
            nv!(drs, 0x0694_D52E, (*mut Handle), &mut session)?;
            drs.session = session;
            nv!(drs, 0x375D_BD6B, (Handle), session)?;
            Ok(drs)
        }
    }

    fn describe(&self, code: Status) -> String {
        let mut text = [0u8; 64];
        // SAFETY: NvAPI_GetErrorMessage writes at most 64 bytes including the null.
        unsafe {
            let f = (self.query)(0x6C2D_048C);
            if !f.is_null() {
                let f: unsafe extern "C" fn(Status, *mut u8) -> Status = std::mem::transmute(f);
                f(code, text.as_mut_ptr());
            }
        }
        let end = text.iter().position(|b| *b == 0).unwrap_or(text.len());
        let name = String::from_utf8_lossy(&text[..end]);
        if name.contains("PRIVILEGE") {
            "NVIDIA settings need administrator rights".into()
        } else {
            format!("NVIDIA driver error {name} ({code})")
        }
    }

    fn save(&self) -> Result<(), String> {
        // SAFETY: the session is open.
        unsafe { nv!(self, 0xFCBC_7E14, (Handle), self.session) }
    }

    fn export(&self, path: &str) -> Result<(), String> {
        let mut path = unicode(path);
        // SAFETY: the session is open and the path is a full NvAPI_UnicodeString.
        unsafe { nv!(self, 0x2BE2_5DF8, (Handle, *mut UnicodeString), self.session, &mut *path) }
    }

    fn import(&self, path: &str) -> Result<(), String> {
        let mut path = unicode(path);
        // SAFETY: as in `export`.
        unsafe { nv!(self, 0xD3ED_E889, (Handle, *mut UnicodeString), self.session, &mut *path) }
    }

    fn find(&self, profile: &NipProfile) -> Result<Handle, String> {
        let mut handle: Handle = std::ptr::null_mut();
        // SAFETY: the session is open and `handle` is a valid out pointer.
        unsafe {
            if profile.is_base() {
                nv!(self, 0xDA84_66A0, (Handle, *mut Handle), self.session, &mut handle)?;
            } else {
                let mut name = unicode(&profile.name);
                nv!(
                    self, 0x7E4A_9A0B, (Handle, *mut UnicodeString, *mut Handle),
                    self.session, &mut *name, &mut handle
                )?;
            }
        }
        Ok(handle)
    }

    fn create(&self, name: &str) -> Result<Handle, String> {
        let mut info = zeroed::<NvDrsProfileV1>();
        info.version = PROFILE_VERSION;
        info.name = *unicode(name);
        let mut handle: Handle = std::ptr::null_mut();
        // SAFETY: the session is open; `info` carries its own version and size.
        unsafe {
            nv!(
                self, 0xCC17_6068, (Handle, *mut NvDrsProfileV1, *mut Handle),
                self.session, &mut *info, &mut handle
            )?;
        }
        Ok(handle)
    }

    fn add_application(&self, profile: Handle, exe: &str) -> Result<(), String> {
        let mut app = zeroed::<NvDrsApplicationV1>();
        app.version = APPLICATION_VERSION;
        app.app_name = *unicode(exe);
        // SAFETY: both handles belong to this session; `app` carries its own version and size.
        unsafe {
            nv!(self, 0x4347_A9DE, (Handle, Handle, *mut NvDrsApplicationV1), self.session, profile, &mut *app)
        }
    }

    fn set(&self, profile: Handle, id: u32, value: &NipValue) -> Result<(), String> {
        let mut setting = encode_setting(id, value);
        // SAFETY: both handles belong to this session; `setting` carries its own version and size.
        unsafe {
            nv!(self, 0x577D_D202, (Handle, Handle, *mut NvDrsSettingV1), self.session, profile, &mut *setting)
        }
    }

    fn get_dword(&self, profile: Handle, id: u32) -> Option<u32> {
        let mut setting = zeroed::<NvDrsSettingV1>();
        setting.version = SETTING_VERSION;
        // SAFETY: as in `set`.
        unsafe {
            nv!(
                self, 0x73BF_8338, (Handle, Handle, u32, *mut NvDrsSettingV1),
                self.session, profile, id, &mut *setting
            )
            .ok()?;
        }
        let v = &setting.current_value;
        (setting.setting_type == 0).then(|| u32::from_le_bytes([v[0], v[1], v[2], v[3]]))
    }
}

/// Applies the profile and returns how many settings were written.
pub fn apply_nvidia_profile(journal: &mut BackupJournal) -> Result<usize, String> {
    let profiles = parse_nip_xml(&nip_bytes().ok_or(NO_PROFILE_HINT)?)?;
    if !live() {
        return Ok(profiles.iter().map(|p| p.settings.len()).sum());
    }
    let drs = Drs::open()?;
    if journal.nvidia_backup_path.is_none() {
        let dir = machine_dir().ok_or("No folder for the NVIDIA backup")?.join("backups");
        std::fs::create_dir_all(&dir).map_err(|e| format!("The NVIDIA backup could not be saved: {e}"))?;
        let path = dir.join("nvidia_drs_backup.txt").to_string_lossy().into_owned();
        drs.export(&path)?;
        journal.nvidia_backup_path = Some(path);
        journal.save()?;
    }
    let mut written = 0;
    let mut first_error = None;
    for profile in &profiles {
        let (handle, created) = match drs.find(profile) {
            Ok(handle) => (handle, false),
            Err(e) if profile.is_base() => return Err(e),
            Err(_) => (drs.create(&profile.name)?, true),
        };
        // NVIDIA's own profile usually lists the game already, so "already in use" is fine there.
        let attached: Vec<_> = profile.executables.iter().map(|e| drs.add_application(handle, e)).collect();
        if created && attached.iter().all(Result::is_err) {
            let why = attached.into_iter().find_map(Result::err).unwrap_or_default();
            return Err(format!("{} could not be linked to its profile: {why}", profile.name));
        }
        for (id, value) in &profile.settings {
            match drs.set(handle, *id, value) {
                Ok(()) => written += 1,
                // A driver can drop a setting between versions; the rest still apply.
                Err(e) => first_error = first_error.or(Some(e)),
            }
        }
    }
    match (written, first_error) {
        (0, Some(e)) => Err(e),
        _ => drs.save().map(|()| written),
    }
}

/// Loads the backup taken before the first apply. `false` when there is none.
pub fn revert_nvidia_profile(journal: &mut BackupJournal) -> Result<bool, String> {
    let Some(path) = journal.nvidia_backup_path.clone() else { return Ok(false) };
    if live() {
        let drs = Drs::open()?;
        drs.import(&path)?;
        drs.save()?;
    }
    journal.nvidia_backup_path = None;
    journal.save()?;
    Ok(true)
}

/// Whether the driver currently holds the profile's values. A driver update can wipe them.
pub fn detect_nvidia_profile_applied() -> bool {
    let Some(profiles) = nip_bytes().and_then(|b| parse_nip_xml(&b).ok()) else { return false };
    let Ok(drs) = Drs::open() else { return false };
    profiles.iter().all(|p| {
        let Ok(handle) = drs.find(p) else { return false };
        let mut dwords = p
            .settings
            .iter()
            .filter_map(|(id, v)| if let NipValue::Dword(v) = v { Some((*id, *v)) } else { None })
            .filter_map(|(id, want)| drs.get_dword(handle, id).map(|have| have == want))
            .take(8)
            .peekable();
        dwords.peek().is_some() && dwords.all(|same| same)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="utf-16"?>
<ArrayOfProfile>
  <Profile><ProfileName>Base Profile</ProfileName><Executeables /><Settings>
    <ProfileSetting><SettingNameInfo /><SettingID>0x10</SettingID><SettingValue>4294967295</SettingValue><ValueType>Dword</ValueType></ProfileSetting>
    <ProfileSetting><SettingNameInfo>x</SettingNameInfo><SettingID>17</SettingID><SettingValue>0AFF10</SettingValue><ValueType>Binary</ValueType></ProfileSetting>
  </Settings></Profile>
  <Profile><ProfileName>Game &amp; Co</ProfileName><Executeables><string>a.exe</string><string>b.exe</string></Executeables><Settings>
    <ProfileSetting><SettingNameInfo /><SettingID>18</SettingID><SettingValue>buffers=(Intel)</SettingValue><ValueType>String</ValueType></ProfileSetting>
  </Settings></Profile>
</ArrayOfProfile>"#;

    #[test]
    fn parse_nip_xml_handles_base_and_game_profiles() {
        assert_eq!(std::mem::size_of::<NvDrsSettingV1>(), 12320);
        assert_eq!(SETTING_VERSION, 0x0001_3020);
        let le: Vec<u8> = [0xFF, 0xFE].into_iter().chain(SAMPLE.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        let be: Vec<u8> = [0xFE, 0xFF].into_iter().chain(SAMPLE.encode_utf16().flat_map(u16::to_be_bytes)).collect();
        let bom: Vec<u8> = [0xEF, 0xBB, 0xBF].into_iter().chain(SAMPLE.bytes()).collect();
        for raw in [SAMPLE.as_bytes().to_vec(), bom, le, be] {
            let p = parse_nip_xml(&raw).unwrap();
            assert_eq!(p.len(), 2);
            assert!(p[0].is_base());
            assert_eq!(p[0].settings, [(16, NipValue::Dword(u32::MAX)), (17, NipValue::Binary(vec![0x0A, 0xFF, 0x10]))]);
            assert!(!p[1].is_base());
            assert_eq!(p[1].name, "Game & Co");
            assert_eq!(p[1].executables, ["a.exe", "b.exe"]);
            assert_eq!(p[1].settings, [(18, NipValue::WString("buffers=(Intel)".into()))]);
        }
        assert!(parse_nip_xml(b"<ArrayOfProfile/>").is_err());
        assert!(parse_nip_xml(SAMPLE.replace("4294967295", "oops").as_bytes()).is_err());

        let bin = encode_setting(17, &NipValue::Binary(vec![1, 2]));
        assert_eq!((bin.setting_type, &bin.current_value[..6]), (1, &[2, 0, 0, 0, 1, 2][..]));
        let text = encode_setting(18, &NipValue::WString("hi".into()));
        assert_eq!((text.setting_type, &text.current_value[..6]), (3, &[b'h', 0, b'i', 0, 0, 0][..]));
    }

    #[cfg(has_embedded_nvidia_profile)]
    #[test]
    fn bundled_nvidia_profile_parses() {
        let p = parse_nip_xml(include_bytes!("../../assets/profiles/tear_nvidia_profile.nip")).unwrap();
        println!("bundled_nvidia_profile_parses profiles={} settings={}", p.len(), p[0].settings.len());
        assert!(p.iter().all(|p| !p.settings.is_empty()));
    }
}
