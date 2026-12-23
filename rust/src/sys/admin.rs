//! Elevation, relaunch, restore points, and whose registry hive this process writes to.
#![allow(unsafe_code)]

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::sys::{live, wide, win_error};

pub fn is_elevated() -> bool {
    let mut token: HANDLE = std::ptr::null_mut();
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut len = 0u32;
    // SAFETY: out pointers are valid for the sizes given, and the token is closed once.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let ok = GetTokenInformation(
            token, TokenElevation, (&raw mut elevation).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut len,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// True when a standard user elevated with someone else's admin account: `HKCU` is then the
/// admin's hive, so per-user tweaks would change the wrong account.
pub fn hkcu_belongs_to_another_user() -> bool {
    use windows_sys::Win32::System::RemoteDesktop::*;
    use windows_sys::Win32::System::WindowsProgramming::GetUserNameW;
    // SAFETY: buffers are sized as declared; the WTS buffer is null-terminated and freed once.
    unsafe {
        let mut own = [0u16; 257];
        let mut own_len = own.len() as u32;
        if GetUserNameW(own.as_mut_ptr(), &mut own_len) == 0 {
            return false;
        }
        let own = String::from_utf16_lossy(&own[..own_len.saturating_sub(1) as usize]);
        let mut buf: *mut u16 = std::ptr::null_mut();
        let mut bytes = 0u32;
        if WTSQuerySessionInformationW(
            std::ptr::null_mut(), WTS_CURRENT_SESSION, WTSUserName, &mut buf, &mut bytes,
        ) == 0 || buf.is_null()
        {
            return false;
        }
        let units = std::slice::from_raw_parts(buf, bytes as usize / 2);
        let session = String::from_utf16_lossy(units);
        WTSFreeMemory(buf.cast());
        let session = session.trim_end_matches('\0');
        !session.is_empty() && !session.eq_ignore_ascii_case(&own)
    }
}

pub type Proc = unsafe extern "system" fn() -> isize;

/// Resolves an optional system export at runtime. The library stays loaded for the process.
pub fn load_proc(dll: &str, name: &std::ffi::CStr) -> Option<Proc> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    // SAFETY: both names are null-terminated.
    unsafe {
        let lib = LoadLibraryW(wide(dll).as_ptr());
        if lib.is_null() { None } else { GetProcAddress(lib, name.as_ptr().cast()) }
    }
}

/// Opens a file or settings link the way Explorer would.
pub fn shell_open(target: &str) -> Result<(), String> {
    if !live() {
        return Ok(());
    }
    shell_execute("open", target, "")
}

fn shell_execute(verb: &str, file: &str, params: &str) -> Result<(), String> {
    let (verb, file, params) = (wide(verb), wide(file), wide(params));
    // SAFETY: all strings are null-terminated and outlive the call.
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), params.as_ptr(), std::ptr::null(), SW_SHOWNORMAL,
        )
    } as usize;
    if rc > 32 { Ok(()) } else { Err(format!("Windows refused to open it (code {rc})")) }
}

/// Quotes one argument the way `CommandLineToArgvW` undoes it.
fn quote_arg(arg: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(slashes + 1));
                slashes = 0;
            }
            _ => slashes = 0,
        }
        out.push(c);
    }
    out.push_str(&"\\".repeat(slashes));
    out.push('"');
    out
}

/// Starts an elevated copy with the same arguments. The caller quits only on `Ok`, so cancelling
/// the UAC prompt keeps this window open.
pub fn relaunch_as_admin() -> Result<(), String> {
    if !live() {
        return Err("Not available in a dry run".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let args: Vec<String> = std::env::args().skip(1).map(|a| quote_arg(&a)).collect();
    shell_execute("runas", &exe.to_string_lossy(), &args.join(" "))
        .map_err(|_| "Tear is still running without administrator rights".to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestorePoint {
    /// Windows created a new point; pass the number to [`end_restore_point`] after the changes.
    Created(i64),
    /// Windows allows one point per 24 hours and silently kept the previous one.
    RecentOneExists,
    DryRun,
}

type SetRestorePointFn = unsafe extern "system" fn(
    *const windows_sys::Win32::System::Restore::RESTOREPOINTINFOW,
    *mut windows_sys::Win32::System::Restore::STATEMGRSTATUS,
) -> i32;

const BEGIN_SYSTEM_CHANGE: u32 = 100;
const END_SYSTEM_CHANGE: u32 = 101;
const MODIFY_SETTINGS: u32 = 12;

/// Resolved at runtime: `windows-sys` imports this from `sfc.dll`, and a missing load-time import
/// would stop Tear from starting at all on editions without System Restore.
fn set_restore_point(event: u32, sequence: i64, description: &str) -> Result<(bool, u32, i64), String> {
    use windows_sys::Win32::System::Restore::{RESTOREPOINTINFOW, STATEMGRSTATUS};
    let mut text = [0u16; 256];
    for (slot, unit) in text.iter_mut().take(255).zip(description.encode_utf16()) {
        *slot = unit;
    }
    let info = RESTOREPOINTINFOW {
        dwEventType: event,
        dwRestorePtType: MODIFY_SETTINGS,
        llSequenceNumber: sequence,
        szDescription: text,
    };
    let mut status = STATEMGRSTATUS::default();
    // SAFETY: the function pointer has the documented `SRSetRestorePointW` signature, and both
    // packed structs live across the call. Packed fields are copied out, never referenced.
    unsafe {
        let Some(proc) = load_proc("srclient.dll", c"SRSetRestorePointW") else {
            return Err("System Restore is not available on this Windows edition".into());
        };
        let call: SetRestorePointFn = std::mem::transmute(proc);
        let ok = call(&info, &mut status) != 0;
        let (code, seq) = (status.nStatus, status.llSequenceNumber);
        Ok((ok, code, seq))
    }
}

/// COM security as in Microsoft's restore-point sample. Once per process, on the worker thread.
fn init_com_security() {
    use windows_sys::Win32::System::Com::*;
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: plain COM initialization with default (null) security descriptors. "Already
    // initialized" results are harmless and ignored.
    ONCE.call_once(|| unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32);
        CoInitializeSecurity(
            std::ptr::null_mut(), -1, std::ptr::null(), std::ptr::null(), RPC_C_AUTHN_LEVEL_PKT_PRIVACY,
            RPC_C_IMP_LEVEL_IDENTIFY, std::ptr::null(), EOAC_NONE as u32, std::ptr::null(),
        );
    });
}

pub fn create_restore_point(description: &str) -> Result<RestorePoint, String> {
    if !live() {
        return Ok(RestorePoint::DryRun);
    }
    if !is_elevated() {
        return Err("Creating a restore point needs administrator rights".into());
    }
    init_com_security();
    let before = last_restore_sequence();
    let (ok, code, seq) = set_restore_point(BEGIN_SYSTEM_CHANGE, 0, description)?;
    match (ok, code) {
        (true, _) if seq == 0 || before.is_some_and(|b| b == seq) => Ok(RestorePoint::RecentOneExists),
        (true, _) => Ok(RestorePoint::Created(seq)),
        // ERROR_SERVICE_DISABLED
        (false, 1058) => Err("System Restore is turned off for drive C:".into()),
        (false, code) => Err(win_error("Creating a restore point", code)),
    }
}

/// Closes the change window opened by [`create_restore_point`].
pub fn end_restore_point(point: RestorePoint) {
    if let RestorePoint::Created(seq) = point
        && live()
    {
        let _ = set_restore_point(END_SYSTEM_CHANGE, seq, "");
    }
}

/// Newest restore point number, used to notice when Windows reused an old one.
fn last_restore_sequence() -> Option<i64> {
    let out = crate::sys::query_hidden(
        "powershell.exe",
        &[
            "-NoProfile", "-NonInteractive", "-Command",
            "(Get-CimInstance -Namespace root/default -ClassName SystemRestore | Measure-Object -Property SequenceNumber -Maximum).Maximum",
        ],
    )
    .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_survive_the_elevated_relaunch() {
        assert_eq!(quote_arg("plain"), "\"plain\"");
        assert_eq!(quote_arg(r#"a "b""#), r#""a \"b\"""#);
        assert_eq!(quote_arg(r"C:\dir\"), r#""C:\dir\\""#);
        assert_eq!(quote_arg(r#"x\"y"#), r#""x\\\"y""#);
    }
}
