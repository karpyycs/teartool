//! Registry and scheduled-task access. Writes are gated by `sys::live`.
#![allow(unsafe_code)]

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::*;

use crate::sys::backup::{BackupJournal, Hive, RegIo, RegKey, RegOriginalValue};
use crate::sys::{live, query_hidden, run_hidden, wide, win_error};

/// An open key, closed on drop.
struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: `self.0` came from a successful open/create and is closed exactly once.
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

fn root(hive: Hive) -> HKEY {
    match hive {
        Hive::Hkcu => HKEY_CURRENT_USER,
        Hive::Hklm => HKEY_LOCAL_MACHINE,
    }
}

fn missing(rc: u32) -> bool {
    rc == ERROR_FILE_NOT_FOUND || rc == ERROR_PATH_NOT_FOUND
}

fn open(hive: Hive, subkey: &str, access: u32) -> Result<Option<Key>, u32> {
    let sub = wide(subkey);
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: `sub` is null-terminated and outlives the call; `key` is a valid out pointer.
    let rc = unsafe { RegOpenKeyExW(root(hive), sub.as_ptr(), 0, access | KEY_WOW64_64KEY, &mut key) };
    match rc {
        ERROR_SUCCESS => Ok(Some(Key(key))),
        rc if missing(rc) => Ok(None),
        rc => Err(rc),
    }
}

/// UTF-16LE registry bytes up to the first null.
fn utf16_string(data: &[u8]) -> String {
    let units: Vec<u16> = data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// Reads a value. `Ok(Absent)` strictly means it does not exist; an unreadable value is an error,
/// so it can never be journaled as something to delete.
pub fn read_value(hive: Hive, subkey: &str, name: &str) -> Result<RegOriginalValue, String> {
    let fail = |rc| win_error(&format!("Reading {name}"), rc);
    let Some(key) = open(hive, subkey, KEY_QUERY_VALUE).map_err(fail)? else {
        return Ok(RegOriginalValue::Absent);
    };
    let name_w = wide(name);
    let mut data = vec![0u8; 256];
    let mut kind = 0u32;
    loop {
        let mut size = data.len() as u32;
        // SAFETY: `data` has `size` writable bytes and every pointer outlives the call.
        let rc = unsafe {
            RegQueryValueExW(key.0, name_w.as_ptr(), std::ptr::null(), &mut kind, data.as_mut_ptr(), &mut size)
        };
        match rc {
            ERROR_SUCCESS => {
                data.truncate(size as usize);
                break;
            }
            ERROR_MORE_DATA => data.resize(size as usize + 16, 0),
            rc if missing(rc) => return Ok(RegOriginalValue::Absent),
            rc => return Err(fail(rc)),
        }
    }
    Ok(match kind {
        REG_DWORD if data.len() == 4 => {
            RegOriginalValue::Dword(u32::from_le_bytes([data[0], data[1], data[2], data[3]]))
        }
        REG_QWORD if data.len() == 8 => {
            RegOriginalValue::Qword(data.iter().rev().fold(0u64, |acc, b| (acc << 8) | u64::from(*b)))
        }
        REG_SZ => RegOriginalValue::String(utf16_string(&data)),
        REG_EXPAND_SZ => RegOriginalValue::ExpandSz(utf16_string(&data)),
        REG_BINARY => RegOriginalValue::Binary(data),
        other => RegOriginalValue::Other(other, data),
    })
}

pub fn read_dword(hive: Hive, subkey: &str, name: &str) -> Option<u32> {
    match read_value(hive, subkey, name) {
        Ok(RegOriginalValue::Dword(v)) => Some(v),
        _ => None,
    }
}

pub fn read_string(hive: Hive, subkey: &str, name: &str) -> Option<String> {
    match read_value(hive, subkey, name) {
        Ok(RegOriginalValue::String(v) | RegOriginalValue::ExpandSz(v)) => Some(v),
        _ => None,
    }
}

pub fn key_exists(hive: Hive, subkey: &str) -> bool {
    matches!(open(hive, subkey, KEY_QUERY_VALUE), Ok(Some(_)))
}

fn write_value(key: &RegKey, value: &RegOriginalValue) -> Result<(), String> {
    if !live() {
        return Ok(());
    }
    let what = format!("Changing {}", key.name);
    let name = wide(&key.name);
    let (kind, bytes): (u32, Vec<u8>) = match value {
        RegOriginalValue::Absent => {
            let Some(k) = open(key.hive, &key.subkey, KEY_SET_VALUE).map_err(|rc| win_error(&what, rc))? else {
                return Ok(());
            };
            // SAFETY: `k` is open and `name` is null-terminated.
            let rc = unsafe { RegDeleteValueW(k.0, name.as_ptr()) };
            if rc != ERROR_SUCCESS && !missing(rc) {
                return Err(win_error(&what, rc));
            }
            drop(k);
            // For a default value the key itself can be the setting, so it goes too once it is empty.
            if key.name.is_empty()
                && value_names(key.hive, &key.subkey).is_empty()
                && subkeys(key.hive, &key.subkey).is_empty()
            {
                let sub = wide(&key.subkey);
                // SAFETY: `sub` is null-terminated and outlives the call.
                let rc = unsafe { RegDeleteKeyExW(root(key.hive), sub.as_ptr(), KEY_WOW64_64KEY, 0) };
                return if rc == ERROR_SUCCESS || missing(rc) { Ok(()) } else { Err(win_error(&what, rc)) };
            }
            return Ok(());
        }
        RegOriginalValue::Dword(v) => (REG_DWORD, v.to_le_bytes().to_vec()),
        RegOriginalValue::Qword(v) => (REG_QWORD, v.to_le_bytes().to_vec()),
        RegOriginalValue::String(s) => (REG_SZ, wide(s).iter().flat_map(|u| u.to_le_bytes()).collect()),
        RegOriginalValue::ExpandSz(s) => (REG_EXPAND_SZ, wide(s).iter().flat_map(|u| u.to_le_bytes()).collect()),
        RegOriginalValue::Binary(b) => (REG_BINARY, b.clone()),
        RegOriginalValue::Other(kind, b) => (*kind, b.clone()),
    };
    let sub = wide(&key.subkey);
    let mut handle: HKEY = std::ptr::null_mut();
    // SAFETY: strings are null-terminated, `handle` is a valid out pointer, and the data pointer
    // and length describe `bytes`, which outlives both calls.
    let rc = unsafe {
        let rc = RegCreateKeyExW(
            root(key.hive), sub.as_ptr(), 0, std::ptr::null(), REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_WOW64_64KEY, std::ptr::null(), &mut handle, std::ptr::null_mut(),
        );
        if rc == ERROR_SUCCESS {
            let k = Key(handle);
            RegSetValueExW(k.0, name.as_ptr(), 0, kind, bytes.as_ptr(), bytes.len() as u32)
        } else {
            rc
        }
    };
    if rc == ERROR_SUCCESS { Ok(()) } else { Err(win_error(&what, rc)) }
}

/// The real registry.
pub struct WinReg;

impl RegIo for WinReg {
    fn read(&self, key: &RegKey) -> Result<RegOriginalValue, String> {
        read_value(key.hive, &key.subkey, &key.name)
    }
    fn write(&self, key: &RegKey, value: &RegOriginalValue) -> Result<(), String> {
        write_value(key, value)
    }
}

/// Subkey names directly under `subkey`.
pub fn subkeys(hive: Hive, subkey: &str) -> Vec<String> {
    let Ok(Some(key)) = open(hive, subkey, KEY_ENUMERATE_SUB_KEYS) else { return Vec::new() };
    let mut out = Vec::new();
    let mut name = [0u16; 256];
    loop {
        let mut len = name.len() as u32;
        // SAFETY: `name` holds `len` writable units; unused out pointers may be null.
        let rc = unsafe {
            RegEnumKeyExW(
                key.0, out.len() as u32, name.as_mut_ptr(), &mut len, std::ptr::null(),
                std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(),
            )
        };
        if rc != ERROR_SUCCESS {
            return out;
        }
        out.push(String::from_utf16_lossy(&name[..len as usize]));
    }
}

/// Value names directly under `subkey`.
pub fn value_names(hive: Hive, subkey: &str) -> Vec<String> {
    let Ok(Some(key)) = open(hive, subkey, KEY_QUERY_VALUE) else { return Vec::new() };
    let mut out = Vec::new();
    // Registry value names are at most 16383 characters.
    let mut name = vec![0u16; 16384];
    loop {
        let mut len = name.len() as u32;
        // SAFETY: as in `subkeys`; type and data are not requested.
        let rc = unsafe {
            RegEnumValueW(
                key.0, out.len() as u32, name.as_mut_ptr(), &mut len, std::ptr::null(),
                std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(),
            )
        };
        if rc != ERROR_SUCCESS {
            return out;
        }
        out.push(String::from_utf16_lossy(&name[..len as usize]));
    }
}

/// Whether a scheduled task is enabled, or `None` when it does not exist (or is hidden from a
/// non-elevated user). Reads the task XML, which unlike the status column is not localized.
pub fn task_enabled(task: &str) -> Option<bool> {
    let out = query_hidden("schtasks.exe", &["/Query", "/TN", task, "/XML"]).ok()?;
    if !out.status.success() {
        return None;
    }
    let xml: String = out.stdout.iter().filter(|b| **b != 0).map(|b| char::from(*b)).collect();
    Some(!task_xml_disabled(&xml))
}

fn task_xml_disabled(xml: &str) -> bool {
    // Triggers have their own <Enabled>; only the one in <Settings> is about the task.
    xml.split_once("<Settings>")
        .and_then(|(_, rest)| rest.split_once("</Settings>"))
        .is_some_and(|(settings, _)| settings.contains("<Enabled>false</Enabled>"))
}

fn set_task(task: &str, enabled: bool) -> Result<(), String> {
    run_hidden("schtasks.exe", &["/Change", "/TN", task, if enabled { "/ENABLE" } else { "/DISABLE" }])
        .map_err(|_| format!("The scheduled task {} could not be changed", task.rsplit('\\').next().unwrap_or(task)))
}

/// Disables a task, recording its state first. `false` when this PC does not have the task.
pub fn disable_task(journal: &mut BackupJournal, task: &str) -> Result<bool, String> {
    let Some(enabled) = task_enabled(task) else { return Ok(false) };
    if !journal.task_originals.contains_key(task) {
        journal.task_originals.insert(task.to_string(), enabled);
        journal.save()?;
    }
    if enabled {
        set_task(task, false)?;
    }
    Ok(true)
}

/// Turns a task back on that something other than Tear turned off.
pub fn enable_task(journal: &mut BackupJournal, task: &str) -> Result<(), String> {
    if task_enabled(task) != Some(false) {
        return Ok(());
    }
    if !journal.task_originals.contains_key(task) {
        journal.task_originals.insert(task.to_string(), false);
        journal.save()?;
    }
    set_task(task, true)
}

/// Puts a task back to its recorded state. `false` when Tear never changed it.
pub fn restore_task(journal: &mut BackupJournal, task: &str) -> Result<bool, String> {
    let Some(&enabled) = journal.task_originals.get(task) else { return Ok(false) };
    if enabled {
        set_task(task, true)?;
    } else if task_enabled(task) == Some(true) {
        set_task(task, false)?;
    }
    journal.task_originals.remove(task);
    journal.save()?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_xml_reads_the_settings_flag_not_the_trigger_flag() {
        let on = "<Triggers><X><Enabled>false</Enabled></X></Triggers><Settings><Enabled>true</Enabled></Settings>";
        let off = "<Triggers><X><Enabled>true</Enabled></X></Triggers><Settings><Enabled>false</Enabled></Settings>";
        assert!(!task_xml_disabled(on));
        assert!(task_xml_disabled(off));
        assert!(!task_xml_disabled("<Settings></Settings>"));
    }
}
