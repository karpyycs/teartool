//! Power plans, AC power values and the Windows 11 power mode, through `powrprof.dll`.
#![allow(unsafe_code)]

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS, LocalFree};
use windows_sys::Win32::System::Power::*;
use windows_sys::core::GUID;

use crate::sys::backup::{BackupJournal, PowerIo, PowerKey, find_profile, format_guid, parse_guid};
use crate::sys::{admin, live, run_hidden, wide, win_error};

pub const TEAR_PLAN: u128 = 0x7e4a1000_7e4a_4b00_a001_000000000001;
const HIGH_PERFORMANCE: u128 = 0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c;
const BALANCED: u128 = 0x381b4222_f694_41f0_9685_ff5bb260df2e;
/// Windows 11 "Best performance" power mode.
const BEST_PERFORMANCE_OVERLAY: u128 = 0xded574b5_45a0_4f42_8737_46345c09c238;

pub const SUB_PROCESSOR: u128 = 0x54533251_82be_4824_96c1_47b60b740d00;
const MIN_PROCESSOR_STATE: u128 = 0x893dee8e_2bef_41e0_89c6_b55d0929964c;
pub const MIN_UNPARKED_CORES: u128 = 0x0cc5b647_c1df_4637_891a_dec35c318583;
/// 0 favors speed, 100 favors saving power.
pub const ENERGY_PREFERENCE: u128 = 0x36687f9e_e3a5_4dbf_b1dc_15eb381c6863;
pub const SUB_DISK: u128 = 0x0012ee47_9041_4b5d_9b77_535fba8b1442;
/// Seconds without use before a hard disk spins down; 0 is never.
pub const DISK_IDLE: u128 = 0x6738e2c4_e8a5_4a42_b16a_e040e769756e;
pub const SUB_PCIEXPRESS: u128 = 0x501a4d13_42af_4429_9fd1_a8218c268e20;
pub const LINK_STATE: u128 = 0xee12f906_d277_404b_b6da_e5fa1a576df5;
pub const SUB_USB: u128 = 0x2a737441_1930_4402_8d77_b2bebba308a3;
pub const USB_SELECTIVE_SUSPEND: u128 = 0x48e6b7a6_50f5_4782_a5d4_53bb8f07e226;

pub const USB3_LINK_POWER: u128 = 0xd4e98f31_5ffe_4ce1_be31_1b38b384c009;

const PLAN_FILE: &str = "tear_power_plan.pow";

fn to_u128(g: &GUID) -> u128 {
    let tail = u64::from_be_bytes(g.data4);
    (u128::from(g.data1) << 96) | (u128::from(g.data2) << 80) | (u128::from(g.data3) << 64) | u128::from(tail)
}

fn check(what: &str, rc: u32) -> Result<(), String> {
    if rc == ERROR_SUCCESS { Ok(()) } else { Err(win_error(what, rc)) }
}

pub fn active_scheme() -> Option<u128> {
    let mut ptr: *mut GUID = std::ptr::null_mut();
    // SAFETY: on success `ptr` is a LocalAlloc'd GUID, read once and then freed.
    unsafe {
        if PowerGetActiveScheme(std::ptr::null_mut(), &mut ptr) != ERROR_SUCCESS || ptr.is_null() {
            return None;
        }
        let scheme = to_u128(&*ptr);
        LocalFree(ptr.cast());
        Some(scheme)
    }
}

fn set_active(scheme: u128) -> Result<(), String> {
    if !live() {
        return Ok(());
    }
    // SAFETY: the GUID outlives the call.
    check("Switching the power plan", unsafe {
        PowerSetActiveScheme(std::ptr::null_mut(), &GUID::from_u128(scheme))
    })
}

type ReadIndexFn = unsafe extern "system" fn(
    windows_sys::Win32::System::Registry::HKEY, *const GUID, *const GUID, *const GUID, *mut u32,
) -> u32;

/// The AC value a scheme uses. A scheme only stores the settings that were changed in it, so a
/// setting that is not found there is looked up in its defaults, then in Balanced.
fn read_ac_with_fallback(scheme: u128, subgroup: u128, setting: u128) -> Result<u32, u32> {
    let read = |f: ReadIndexFn, scheme: u128| {
        let mut value = 0u32;
        // SAFETY: GUID temporaries live until the call returns; `value` is a valid out pointer.
        let rc = unsafe {
            f(
                std::ptr::null_mut(), &GUID::from_u128(scheme), &GUID::from_u128(subgroup),
                &GUID::from_u128(setting), &mut value,
            )
        };
        if rc == ERROR_SUCCESS { Ok(value) } else { Err(rc) }
    };
    let mut result = read(PowerReadACValueIndex, scheme);
    let fallbacks: [(ReadIndexFn, u128); 3] = [
        (PowerReadACDefaultIndex, scheme),
        (PowerReadACValueIndex, BALANCED),
        (PowerReadACDefaultIndex, BALANCED),
    ];
    for (f, from) in fallbacks {
        if result != Err(ERROR_FILE_NOT_FOUND) {
            break;
        }
        result = read(f, from);
    }
    result
}

/// What Windows ships with, for the settings Tear changes.
pub fn known_default(setting: u128) -> Option<u32> {
    match setting {
        USB_SELECTIVE_SUSPEND => Some(1),
        LINK_STATE => Some(2),
        MIN_UNPARKED_CORES => Some(5),
        ENERGY_PREFERENCE => Some(33),
        DISK_IDLE => Some(1200),
        USB3_LINK_POWER => Some(2),
        _ => None,
    }
}

/// Whether a scheme, or a setting when one is given, has a name in the power settings store.
fn has_name(scheme: Option<u128>, setting: Option<(u128, u128)>) -> bool {
    let scheme = scheme.map(GUID::from_u128);
    let setting = setting.map(|(sub, set)| (GUID::from_u128(sub), GUID::from_u128(set)));
    let or_null = |g: Option<&GUID>| g.map_or(std::ptr::null(), std::ptr::from_ref);
    let mut size = 0u32;
    // SAFETY: every GUID outlives the call, and a null buffer only asks for the size.
    let rc = unsafe {
        PowerReadFriendlyName(
            std::ptr::null_mut(), or_null(scheme.as_ref()), or_null(setting.as_ref().map(|s| &s.0)),
            or_null(setting.as_ref().map(|s| &s.1)), std::ptr::null_mut(), &mut size,
        )
    };
    matches!(rc, ERROR_SUCCESS | ERROR_MORE_DATA)
}

/// `false` when Windows does not know this power setting on this PC at all.
pub fn setting_exists_on_pc(subgroup: u128, setting: u128) -> bool {
    read_ac_with_fallback(active_scheme().unwrap_or(BALANCED), subgroup, setting).is_ok()
        || has_name(None, Some((subgroup, setting)))
}

/// The real power settings store. Writing to the active scheme also re-applies it.
pub struct WinPower;

impl PowerIo for WinPower {
    fn read(&self, key: &PowerKey) -> Result<u32, String> {
        read_ac_with_fallback(key.scheme, key.subgroup, key.setting)
            .map_err(|rc| win_error("Reading a power setting", rc))
    }

    fn scheme_exists(&self, scheme: u128) -> bool {
        has_name(Some(scheme), None)
    }

    fn write(&self, key: &PowerKey, value: u32) -> Result<(), String> {
        if !live() {
            return Ok(());
        }
        // SAFETY: GUID temporaries live until the call returns.
        let rc = unsafe {
            PowerWriteACValueIndex(
                std::ptr::null_mut(), &GUID::from_u128(key.scheme), &GUID::from_u128(key.subgroup),
                &GUID::from_u128(key.setting), value,
            )
        };
        check("Changing a power setting", rc)?;
        if active_scheme() == Some(key.scheme) { set_active(key.scheme) } else { Ok(()) }
    }
}

fn plan_bytes() -> Option<Vec<u8>> {
    if let Some(bytes) = find_profile(PLAN_FILE) {
        return Some(bytes);
    }
    #[cfg(has_embedded_power_plan)]
    return Some(include_bytes!("../../assets/profiles/tear_power_plan.pow").to_vec());
    #[cfg(not(has_embedded_power_plan))]
    None
}

fn delete_scheme(scheme: u128) {
    if live() {
        // SAFETY: the GUID outlives the call. Failure means there was nothing to delete.
        unsafe {
            PowerDeleteScheme(std::ptr::null_mut(), &GUID::from_u128(scheme));
        }
    }
}

fn import_plan(bytes: &[u8]) -> Result<(), String> {
    if !live() {
        return Ok(());
    }
    // Written where only this user (or the elevated admin) keeps state, not a guessable temp name.
    let dir = crate::sys::backup::machine_dir().ok_or("No folder for the power plan")?;
    let file = dir.join(PLAN_FILE);
    std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::write(&file, bytes))
        .map_err(|e| format!("The power plan could not be unpacked: {e}"))?;
    let path = file.to_string_lossy().into_owned();
    let mut target = GUID::from_u128(TEAR_PLAN);
    let mut target_ptr: *mut GUID = &mut target;
    // SAFETY: the path is null-terminated, and `target_ptr` points at the GUID to import into.
    let rc = unsafe { PowerImportPowerScheme(std::ptr::null_mut(), wide(&path).as_ptr(), &mut target_ptr) };
    let result = if rc == ERROR_SUCCESS {
        Ok(())
    } else {
        run_hidden("powercfg.exe", &["/import", &path, &format_guid(TEAR_PLAN)])
    };
    let _ = std::fs::remove_file(&file);
    result.map_err(|_| win_error("Importing the power plan", rc))
}

/// Without a `.pow`: a copy of High Performance, or of Balanced on Modern Standby PCs.
fn duplicate_plan() -> Result<(), String> {
    if !live() {
        return Ok(());
    }
    let mut target = GUID::from_u128(TEAR_PLAN);
    let mut rc = 0;
    for source in [HIGH_PERFORMANCE, BALANCED] {
        let mut target_ptr: *mut GUID = &mut target;
        // SAFETY: both GUIDs outlive the call; the destination names the new scheme.
        rc = unsafe { PowerDuplicateScheme(std::ptr::null_mut(), &GUID::from_u128(source), &mut target_ptr) };
        if rc == ERROR_SUCCESS {
            for (subgroup, setting, value) in
                [(SUB_PROCESSOR, MIN_PROCESSOR_STATE, 100), (SUB_PCIEXPRESS, LINK_STATE, 0)]
            {
                // Tear's own scheme: nothing to back up, it is deleted on revert.
                let _ = WinPower.write(&PowerKey { scheme: TEAR_PLAN, subgroup, setting }, value);
            }
            return Ok(());
        }
    }
    Err(win_error("Creating the power plan", rc))
}

fn name_plan() {
    if !live() {
        return;
    }
    let name = wide("Tear Performance");
    // SAFETY: the buffer length is in bytes and covers the terminating null.
    unsafe {
        PowerWriteFriendlyName(
            std::ptr::null_mut(), &GUID::from_u128(TEAR_PLAN), std::ptr::null(), std::ptr::null(),
            name.as_ptr().cast(), (name.len() * 2) as u32,
        );
    }
}

type OverlayFn = unsafe extern "system" fn(*mut GUID) -> u32;

/// Undocumented exports, so both are optional and every failure is ignored.
fn overlay_fn(name: &std::ffi::CStr) -> Option<OverlayFn> {
    // SAFETY: both overlay functions take one GUID pointer and return a Win32 error.
    admin::load_proc("powrprof.dll", name).map(|f| unsafe { std::mem::transmute::<admin::Proc, OverlayFn>(f) })
}

fn overlay() -> Option<u128> {
    let get = overlay_fn(c"PowerGetActualOverlayScheme")?;
    let mut guid = GUID::from_u128(0);
    // SAFETY: `guid` is a valid out pointer.
    (unsafe { get(&mut guid) } == ERROR_SUCCESS).then(|| to_u128(&guid))
}

fn set_overlay(overlay: u128) {
    if live()
        && let Some(set) = overlay_fn(c"PowerSetActiveOverlayScheme")
    {
        // SAFETY: the function only reads the GUID.
        unsafe {
            set(&mut GUID::from_u128(overlay));
        }
    }
}

pub fn is_power_plan_active() -> bool {
    active_scheme() == Some(TEAR_PLAN)
}

pub fn apply_power_plan(journal: &mut BackupJournal) -> Result<(), String> {
    let current = active_scheme().ok_or("The active power plan could not be read")?;
    if current == TEAR_PLAN {
        return Ok(());
    }
    journal.original_power_plan_guid.get_or_insert(format_guid(current));
    if journal.original_power_overlay_guid.is_none() {
        journal.original_power_overlay_guid = overlay().map(format_guid);
    }
    journal.save()?;
    delete_scheme(TEAR_PLAN);
    match plan_bytes() {
        Some(bytes) => import_plan(&bytes)?,
        None => duplicate_plan()?,
    }
    name_plan();
    set_active(TEAR_PLAN)?;
    set_overlay(BEST_PERFORMANCE_OVERLAY);
    Ok(())
}

/// Reactivates the previous plan and removes Tear's. `false` when Tear's plan was not in use.
pub fn revert_power_plan(journal: &mut BackupJournal) -> Result<bool, String> {
    let original = journal.original_power_plan_guid.as_deref().and_then(parse_guid);
    if original.is_none() && !is_power_plan_active() {
        return Ok(false);
    }
    // Leave the plan alone if the user has picked another one since.
    if is_power_plan_active() {
        set_active(original.unwrap_or(BALANCED)).or_else(|_| set_active(BALANCED))?;
    }
    if let Some(overlay) = journal.original_power_overlay_guid.as_deref().and_then(parse_guid) {
        set_overlay(overlay);
    }
    delete_scheme(TEAR_PLAN);
    journal.original_power_plan_guid = None;
    journal.original_power_overlay_guid = None;
    journal.save()?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_conversions_agree() {
        for g in [TEAR_PLAN, HIGH_PERFORMANCE, BALANCED] {
            assert_eq!(to_u128(&GUID::from_u128(g)), g);
            assert_eq!(parse_guid(&format_guid(g)), Some(g));
        }
        assert_eq!(format_guid(BALANCED), "381b4222-f694-41f0-9685-ff5bb260df2e");
    }

    /// A mistyped GUID only shows up as "error 2" at runtime, so compare them with Windows' own.
    #[test]
    fn power_guids_match_windows_aliases() {
        let out = crate::sys::query_hidden("powercfg.exe", &["/aliases"]).unwrap();
        let aliases = String::from_utf8_lossy(&out.stdout).to_lowercase();
        for (alias, guid) in [
            ("scheme_balanced", BALANCED),
            ("scheme_min", HIGH_PERFORMANCE),
            ("sub_processor", SUB_PROCESSOR),
            ("procthrottlemin", MIN_PROCESSOR_STATE),
            ("sub_pciexpress", SUB_PCIEXPRESS),
            ("aspm", LINK_STATE),
            ("sub_disk", SUB_DISK),
            ("diskidle", DISK_IDLE),
        ] {
            let found = aliases
                .lines()
                .filter_map(|l| l.trim().split_once(char::is_whitespace))
                .find(|(_, name)| name.trim() == alias)
                .and_then(|(id, _)| parse_guid(id));
            assert_eq!(found.map(format_guid), Some(format_guid(guid)), "{alias}");
        }
    }

    #[test]
    fn power_settings_read_on_this_pc() {
        let scheme = active_scheme().expect("an active power plan");
        println!("power_settings_read_on_this_pc active plan {}", format_guid(scheme));
        assert!(WinPower.scheme_exists(scheme));
        assert!(!WinPower.scheme_exists(0xDEAD), "a deleted plan must not look alive");
        assert!(!setting_exists_on_pc(SUB_USB, 0xDEAD));
        for (id, subgroup, setting) in [
            ("usb-power-saving", SUB_USB, USB_SELECTIVE_SUSPEND),
            ("pcie-aspm", SUB_PCIEXPRESS, LINK_STATE),
            ("core-parking", SUB_PROCESSOR, MIN_UNPARKED_CORES),
            ("cpu-energy", SUB_PROCESSOR, ENERGY_PREFERENCE),
            ("disk-sleep", SUB_DISK, DISK_IDLE),
            ("usb3-link-power", SUB_USB, USB3_LINK_POWER),
        ] {
            let value = WinPower.read(&PowerKey { scheme, subgroup, setting });
            let exists = setting_exists_on_pc(subgroup, setting);
            println!("power_settings_read_on_this_pc {id}: read={value:?} exists={exists}");
            // A setting this PC does not have is blocked in the UI, so it is never read or written.
            assert!(value.is_ok() || !exists, "{id}: {value:?}");
            assert!(known_default(setting).is_some(), "{id}");
        }
    }
}
