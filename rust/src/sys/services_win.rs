//! Windows services through the Service Control Manager, and Defender through its policies.
#![allow(unsafe_code)]

use std::collections::BTreeMap;

use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SERVICE_DOES_NOT_EXIST, GetLastError};
use windows_sys::Win32::System::Services::*;

use crate::data::services::{SERVICE_CATEGORIES, WindowsServiceUnit};
use crate::sys::backup::{BackupJournal, Hive, RegKey, RegOriginalValue};
use crate::sys::reg_win::{WinReg, read_dword};
use crate::sys::{live, wide, win_error};

/// Disabling any of these breaks networking, sign-in, UAC, the Store or anti-cheat.
const CRITICAL_DO_NOT_DISABLE: [&str; 14] = [
    "Dnscache", "KeyIso", "NgcSvc", "NgcCtnrSvc", "CryptSvc", "TimeBrokerSvc", "AppXSvc",
    "Appinfo", "RpcSs", "DcomLaunch", "PlugPlay", "Winmgmt", "EventLog", "ProfSvc",
];
/// Every driver and service type, per-user instances included (`SERVICE_TYPE_ALL`).
const SERVICE_TYPE_ALL: u32 = 0x3FF;
/// Protected by Windows; Tear never opens them.
const DEFENDER_SERVICES: [&str; 5] = ["WinDefend", "WdNisSvc", "WdFilter", "Sense", "SecurityHealthService"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceError {
    Missing,
    /// The service's own permissions refuse changes, even to administrators.
    Protected,
    Other(u32),
}

impl ServiceError {
    fn last() -> Self {
        // SAFETY: reads this thread's last error.
        match unsafe { GetLastError() } {
            ERROR_SERVICE_DOES_NOT_EXIST => Self::Missing,
            ERROR_ACCESS_DENIED => Self::Protected,
            code => Self::Other(code),
        }
    }

    pub fn message(self, name: &str) -> String {
        match self {
            Self::Missing => format!("{name} is not installed on this PC"),
            Self::Protected => format!("{name} is protected by Windows"),
            Self::Other(code) => win_error(&format!("Changing {name}"), code),
        }
    }
}

/// An SCM or service handle, closed on drop.
struct Handle(SC_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a valid handle closed exactly once.
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}

fn manager(access: u32) -> Result<Handle, ServiceError> {
    // SAFETY: null names mean this PC and the active database.
    let h = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), access) };
    if h.is_null() { Err(ServiceError::last()) } else { Ok(Handle(h)) }
}

fn open(scm: &Handle, name: &str, access: u32) -> Result<Handle, ServiceError> {
    // SAFETY: `scm` is open and the name is null-terminated.
    let h = unsafe { OpenServiceW(scm.0, wide(name).as_ptr(), access) };
    if h.is_null() { Err(ServiceError::last()) } else { Ok(Handle(h)) }
}

fn start_type(service: &Handle) -> Result<u32, ServiceError> {
    // The struct is followed by its strings; 8 KB is the documented maximum. `u64` keeps the
    // buffer aligned for the struct's pointers.
    let mut buf = vec![0u64; 1024];
    let mut needed = 0u32;
    // SAFETY: the buffer is aligned and its byte length is passed along.
    unsafe {
        let config = buf.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
        if QueryServiceConfigW(service.0, config, 8192, &mut needed) == 0 {
            return Err(ServiceError::last());
        }
        Ok((*config).dwStartType)
    }
}

pub fn units() -> impl Iterator<Item = &'static WindowsServiceUnit> {
    SERVICE_CATEGORIES.iter().flat_map(|c| c.subgroups).flat_map(|g| g.units)
}

/// Start type of every service Tear lists, by unit id.
pub fn query_all_service_states() -> BTreeMap<&'static str, Result<u32, ServiceError>> {
    let scm = match manager(SC_MANAGER_CONNECT) {
        Ok(scm) => scm,
        Err(e) => return units().map(|u| (u.id, Err(e))).collect(),
    };
    units()
        .map(|u| (u.id, open(&scm, u.service_name, SERVICE_QUERY_CONFIG).and_then(|s| start_type(&s))))
        .collect()
}

fn change_start_type(service: &Handle, start: u32) -> Result<(), ServiceError> {
    // SAFETY: null pointers and SERVICE_NO_CHANGE leave every other field as it is.
    let ok = unsafe {
        ChangeServiceConfigW(
            service.0, SERVICE_NO_CHANGE, start, SERVICE_NO_CHANGE, std::ptr::null(), std::ptr::null(),
            std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(),
        )
    };
    if ok == 0 { Err(ServiceError::last()) } else { Ok(()) }
}

fn is_untouchable(name: &str) -> bool {
    CRITICAL_DO_NOT_DISABLE.iter().chain(&DEFENDER_SERVICES).any(|c| c.eq_ignore_ascii_case(name))
}

/// Best effort: a service that will not stop now simply does not start after the next reboot.
fn stop(scm: &Handle, name: &str) {
    if let Ok(service) = open(scm, name, SERVICE_STOP) {
        let mut status = SERVICE_STATUS::default();
        // SAFETY: the handle has SERVICE_STOP access and `status` is a valid out pointer.
        unsafe {
            ControlService(service.0, SERVICE_CONTROL_STOP, &mut status);
        }
    }
}

/// Running per-user copies of a template service, named `<name>_<session suffix>`.
fn running_instances(name: &str) -> Vec<String> {
    let Ok(scm) = manager(SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE) else { return Vec::new() };
    let prefix = format!("{}_", name.to_lowercase());
    let mut out = Vec::new();
    // The documented maximum buffer; more services are fetched with the resume handle.
    let mut buf = vec![0u64; 32 * 1024];
    let mut resume = 0u32;
    loop {
        let (mut needed, mut count) = (0u32, 0u32);
        // SAFETY: the buffer is aligned and its byte length passed; on return it holds `count`
        // entries whose string pointers point into the same buffer.
        unsafe {
            let ok = EnumServicesStatusExW(
                scm.0, SC_ENUM_PROCESS_INFO, SERVICE_TYPE_ALL, SERVICE_ACTIVE, buf.as_mut_ptr().cast(),
                (buf.len() * 8) as u32, &mut needed, &mut count, &mut resume, std::ptr::null(),
            );
            let entries = buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>();
            for i in 0..count as usize {
                let ptr = (*entries.add(i)).lpServiceName;
                let len = (0..).take_while(|n| *ptr.add(*n) != 0).count();
                let service = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                if service.to_lowercase().starts_with(&prefix) {
                    out.push(service);
                }
            }
            if ok != 0 || count == 0 || resume == 0 {
                return out;
            }
        }
    }
}

/// Disables a service (recording its start type first) or restores the recorded start type.
/// Start types Windows ships with; everything else in the list starts on demand.
const STARTS_WITH_WINDOWS: [&str; 12] = [
    "CDPSvc", "DPS", "DiagTrack", "FontCache", "LanmanServer", "NlaSvc", "OneSyncSvc", "PcaSvc", "Spooler",
    "SysMain", "WSearch", "WpnService",
];

fn default_start_type(name: &str) -> u32 {
    if STARTS_WITH_WINDOWS.contains(&name) { SERVICE_AUTO_START } else { SERVICE_DEMAND_START }
}

/// Turns a service on: back to how Tear found it, or to the Windows default when it was already
/// off by then.
pub fn enable_service(name: &str, journal: &mut BackupJournal) -> Result<(), String> {
    if journal.service_originals.get(name).is_some_and(|original| *original != SERVICE_DISABLED) {
        return restore_service(name, journal).map(|_| ());
    }
    let fail = |e: ServiceError| e.message(name);
    let scm = manager(SC_MANAGER_CONNECT).map_err(fail)?;
    let current = open(&scm, name, SERVICE_QUERY_CONFIG).and_then(|s| start_type(&s)).map_err(fail)?;
    if current != SERVICE_DISABLED || !live() {
        return Ok(());
    }
    let service = open(&scm, name, SERVICE_CHANGE_CONFIG).map_err(fail)?;
    journal.service_originals.insert(name.to_string(), current);
    journal.save()?;
    change_start_type(&service, default_start_type(name)).map_err(fail)
}

pub fn set_service_disabled(name: &str, disable: bool, journal: &mut BackupJournal) -> Result<(), String> {
    if !disable {
        return enable_service(name, journal);
    }
    if is_untouchable(name) {
        return Err(ServiceError::Protected.message(name));
    }
    let fail = |e: ServiceError| e.message(name);
    let scm = manager(SC_MANAGER_CONNECT).map_err(fail)?;
    let original = open(&scm, name, SERVICE_QUERY_CONFIG).and_then(|s| start_type(&s)).map_err(fail)?;
    if original == SERVICE_DISABLED {
        return Ok(());
    }
    if !live() {
        return Ok(());
    }
    let service = open(&scm, name, SERVICE_CHANGE_CONFIG).map_err(fail)?;
    let recorded_now = !journal.service_originals.contains_key(name);
    if recorded_now {
        journal.service_originals.insert(name.to_string(), original);
        journal.save()?;
    }
    if let Err(e) = change_start_type(&service, SERVICE_DISABLED) {
        if recorded_now {
            journal.service_originals.remove(name);
            journal.save()?;
        }
        return Err(fail(e));
    }
    stop(&scm, name);
    for instance in running_instances(name) {
        stop(&scm, &instance);
    }
    Ok(())
}

/// `false` when Tear never changed this service, so there is no known start type to restore.
pub fn restore_service(name: &str, journal: &mut BackupJournal) -> Result<bool, String> {
    let Some(&original) = journal.service_originals.get(name) else { return Ok(false) };
    if live() {
        let result = manager(SC_MANAGER_CONNECT)
            .and_then(|scm| open(&scm, name, SERVICE_CHANGE_CONFIG))
            .and_then(|s| change_start_type(&s, original));
        match result {
            // Uninstalled since: nothing left to restore.
            Ok(()) | Err(ServiceError::Missing) => {}
            Err(e) => return Err(e.message(name)),
        }
    }
    journal.service_originals.remove(name);
    journal.save()?;
    Ok(true)
}

// ---------------------------------------------------------------------------- Defender

const REALTIME: &str = r"SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection";
const REALTIME_VALUES: [&str; 5] = [
    "DisableRealtimeMonitoring", "DisableBehaviorMonitoring", "DisableOnAccessProtection",
    "DisableScanOnRealtimeEnable", "DisableIOAVProtection",
];

fn tamper_value_is_on(value: u32) -> bool {
    value & 1 == 1
}

pub fn tamper_protection_on() -> bool {
    read_dword(Hive::Hklm, r"SOFTWARE\Microsoft\Windows Defender\Features", "TamperProtection")
        .is_some_and(tamper_value_is_on)
}

pub fn defender_disabled() -> bool {
    read_dword(Hive::Hklm, REALTIME, REALTIME_VALUES[0]) == Some(1)
}

/// Writes or restores the documented real-time policies. While Tamper Protection is on Windows
/// ignores them, so callers check that first and send the user to Windows Security instead.
pub fn set_defender_disabled(disable: bool, journal: &mut BackupJournal) -> Result<(), String> {
    for name in REALTIME_VALUES {
        let key = RegKey::new(Hive::Hklm, REALTIME, name);
        if disable {
            journal.write_reg(&WinReg, &key, &RegOriginalValue::Dword(1))?;
        } else {
            journal.restore_reg(&WinReg, &key)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_services_are_all_listed() {
        assert!(STARTS_WITH_WINDOWS.iter().all(|name| units().any(|u| u.service_name == *name)));
        assert_eq!(default_start_type("Spooler"), 2);
        assert_eq!(default_start_type("PhoneSvc"), 3);
    }

    #[test]
    fn protected_services_are_refused_and_never_listed() {
        assert!(units().all(|u| !is_untouchable(u.service_name)));
        let mut journal = BackupJournal::default();
        for name in CRITICAL_DO_NOT_DISABLE.iter().chain(&DEFENDER_SERVICES) {
            assert!(set_service_disabled(name, true, &mut journal).is_err(), "{name}");
        }
        assert!(journal.is_empty());
        assert_eq!([0, 1, 4, 5].map(tamper_value_is_on), [false, true, false, true]);
    }
}
