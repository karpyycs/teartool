//! Startup apps, toggled the way Task Manager does it: the entry itself is never deleted.

use std::path::PathBuf;

use crate::sys::backup::{BackupJournal, Hive, RegKey, RegOriginalValue};
use crate::sys::reg_win::{WinReg, read_string, read_value, value_names};

const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    /// The command line or shortcut path.
    pub command: String,
    pub icon_source: Option<String>,
    pub enabled: bool,
    /// All-users entries need administrator rights to change.
    pub machine: bool,
    /// Where Windows stores the enabled flag.
    pub approved: RegKey,
}

/// Even first byte means enabled (`02`, `06`), odd means disabled (`03`, `07`).
fn approved_enabled(value: &RegOriginalValue) -> bool {
    match value {
        RegOriginalValue::Binary(b) => b.first().is_none_or(|v| v & 1 == 0),
        _ => true,
    }
}

fn entry(hive: Hive, list: &str, name: &str, command: String, icon_source: Option<String>) -> StartupEntry {
    let approved = RegKey::new(hive, format!("{APPROVED}\\{list}"), name);
    let enabled = read_value(hive, &approved.subkey, name).map_or(true, |v| approved_enabled(&v));
    let shown = name.strip_suffix(".lnk").or_else(|| name.strip_suffix(".url")).unwrap_or(name);
    StartupEntry {
        id: format!("startup:{}", approved.journal_key()),
        name: shown.to_string(),
        command,
        icon_source,
        enabled,
        machine: hive == Hive::Hklm,
        approved,
    }
}

pub fn list_startup_entries() -> Vec<StartupEntry> {
    let mut out = Vec::new();
    for (hive, run, list) in [(Hive::Hkcu, RUN, "Run"), (Hive::Hklm, RUN, "Run"), (Hive::Hklm, RUN32, "Run32")] {
        for name in value_names(hive, run).into_iter().filter(|n| !n.is_empty()) {
            let command = read_string(hive, run, &name).unwrap_or_default();
            let icon = crate::sys::debloat_win::icon_source_from_command(&command);
            out.push(entry(hive, list, &name, command, icon));
        }
    }
    for (hive, root) in [(Hive::Hkcu, "APPDATA"), (Hive::Hklm, "ProgramData")] {
        let Some(root) = std::env::var_os(root) else { continue };
        let dir = PathBuf::from(root).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
        for file in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let path = file.path().to_string_lossy().into_owned();
            out.push(entry(hive, "StartupFolder", &name, path.clone(), Some(path)));
        }
    }
    out.sort_by_key(|e| e.name.to_lowercase());
    out
}

/// Flips the enabled flag, recording the original bytes in the journal.
pub fn set_startup_enabled(entry: &StartupEntry, enabled: bool, journal: &mut BackupJournal) -> Result<(), String> {
    let mut bytes = vec![0u8; 12];
    bytes[0] = if enabled { 0x02 } else { 0x03 };
    journal.write_reg(&WinReg, &entry.approved, &RegOriginalValue::Binary(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_flag_and_journal_keys() {
        let bin = |b: u8| RegOriginalValue::Binary(vec![b, 0, 0, 0]);
        assert_eq!([2, 3, 6, 7].map(|b| approved_enabled(&bin(b))), [true, false, true, false]);
        assert!(approved_enabled(&RegOriginalValue::Absent));
        // Run values may contain backslashes; the journal key must still parse back exactly.
        let key = RegKey::new(Hive::Hkcu, r"Software\X", r"odd\name");
        assert_eq!(RegKey::parse(&key.journal_key()), Some(key));
    }
}
