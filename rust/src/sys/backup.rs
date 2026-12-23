//! The rollback journal and user settings.
//!
//! Every change Tear makes records the value it is about to replace first, and that record is
//! on disk before Windows is touched. The first recorded value always wins, so toggling a tweak
//! repeatedly can never lose what the PC looked like before Tear.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// A registry value as it was before Tear changed it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegOriginalValue {
    /// The value did not exist, so reverting deletes it.
    Absent,
    Dword(u32),
    Qword(u64),
    String(String),
    ExpandSz(String),
    Binary(Vec<u8>),
    /// Any other registry type, kept byte for byte.
    Other(u32, Vec<u8>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hive {
    Hkcu,
    Hklm,
}

/// One registry value. Journaled as `HIVE\subkey\value`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegKey {
    pub hive: Hive,
    pub subkey: String,
    pub name: String,
}

/// Value names may contain backslashes, which would be ambiguous in a journal key.
const ESCAPED_BACKSLASH: &str = "\u{1}";

impl RegKey {
    pub fn new(hive: Hive, subkey: impl Into<String>, name: impl Into<String>) -> Self {
        Self { hive, subkey: subkey.into(), name: name.into() }
    }

    pub fn journal_key(&self) -> String {
        let hive = match self.hive {
            Hive::Hkcu => "HKCU",
            Hive::Hklm => "HKLM",
        };
        format!("{hive}\\{}\\{}", self.subkey, self.name.replace('\\', ESCAPED_BACKSLASH))
    }

    pub fn parse(key: &str) -> Option<Self> {
        let (hive, rest) = key.split_once('\\')?;
        let (subkey, name) = rest.rsplit_once('\\')?;
        let hive = match hive {
            "HKCU" => Hive::Hkcu,
            "HKLM" => Hive::Hklm,
            _ => return None,
        };
        Some(Self::new(hive, subkey, name.replace(ESCAPED_BACKSLASH, "\\")))
    }
}

/// One AC power setting of one scheme. Journaled as `scheme|subgroup|setting`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerKey {
    pub scheme: u128,
    pub subgroup: u128,
    pub setting: u128,
}

impl PowerKey {
    pub fn journal_key(&self) -> String {
        format!(
            "{}|{}|{}",
            format_guid(self.scheme),
            format_guid(self.subgroup),
            format_guid(self.setting)
        )
    }

    pub fn parse(key: &str) -> Option<Self> {
        let mut parts = key.split('|').map(parse_guid);
        let parsed = Self { scheme: parts.next()??, subgroup: parts.next()??, setting: parts.next()?? };
        parts.next().is_none().then_some(parsed)
    }
}

pub fn format_guid(g: u128) -> String {
    let h = format!("{g:032x}");
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

pub fn parse_guid(s: &str) -> Option<u128> {
    let hex: String = s.trim().trim_matches(['{', '}']).chars().filter(|c| *c != '-').collect();
    (hex.len() == 32).then(|| u128::from_str_radix(&hex, 16).ok()).flatten()
}

/// Reads and writes registry values. Tests use an in-memory fake instead of the real registry.
pub trait RegIo {
    fn read(&self, key: &RegKey) -> Result<RegOriginalValue, String>;
    /// Writing `Absent` deletes the value.
    fn write(&self, key: &RegKey, value: &RegOriginalValue) -> Result<(), String>;
}

/// Reads and writes AC power values. Tests use an in-memory fake.
pub trait PowerIo {
    fn read(&self, key: &PowerKey) -> Result<u32, String>;
    fn write(&self, key: &PowerKey, value: u32) -> Result<(), String>;
    /// `false` once the user deleted the power plan.
    fn scheme_exists(&self, scheme: u128) -> bool;
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkBackup {
    /// Adapter GUID (`{…}`), the only name that is not localized.
    pub adapter_guid: String,
    /// Static DNS lists before Tear; empty means the adapter used DHCP.
    pub dns_v4: String,
    pub dns_v6: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupJournal {
    pub registry_originals: BTreeMap<String, RegOriginalValue>,
    /// Service name to its original `dwStartType`.
    pub service_originals: BTreeMap<String, u32>,
    /// Scheduled task path to whether it was enabled.
    pub task_originals: BTreeMap<String, bool>,
    pub power_value_originals: BTreeMap<String, u32>,
    pub original_power_plan_guid: Option<String>,
    pub original_power_overlay_guid: Option<String>,
    /// DNS before Tear, one entry per adapter it changed.
    pub original_network: Vec<NetworkBackup>,
    /// Registry keys of NIC properties changed by the network optimizer.
    pub network_keys: Vec<String>,
    pub original_tcp_autotuning: Option<String>,
    pub msi_originals: BTreeMap<String, Option<u32>>,
    pub nvidia_backup_path: Option<String>,
    pub hibernation_was_on: Option<bool>,
    /// The boot entry's `disabledynamictick`: "yes", "no" or "absent".
    pub dynamic_tick_original: Option<String>,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl BackupJournal {
    /// Loads this user's journal. A damaged file is set aside, never overwritten.
    pub fn load() -> Self {
        let Some(path) = machine_dir().map(|d| d.join("backups").join("journal.json")) else {
            return Self::default();
        };
        match Self::load_at(&path) {
            Ok(journal) => journal,
            Err(_) => {
                if crate::sys::live() {
                    let stamp = std::time::UNIX_EPOCH.elapsed().map(|d| d.as_secs()).unwrap_or(0);
                    let _ = std::fs::rename(&path, path.with_extension(format!("damaged-{stamp}.json")));
                }
                Self { path: Some(path), ..Self::default() }
            }
        }
    }

    /// Loads the journal at `path`; a missing file is an empty journal.
    pub fn load_at(path: &Path) -> Result<Self, String> {
        let mut journal = match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("journal is damaged: {e}"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(format!("journal could not be read: {e}")),
        };
        journal.path = Some(path.to_path_buf());
        Ok(journal)
    }

    /// Persists the journal. Callers do this before each change, and stop if it fails.
    pub fn save(&self) -> Result<(), String> {
        if !crate::sys::live() {
            return Ok(());
        }
        let path = self.path.as_deref().ok_or("No place to store the rollback journal")?;
        self.save_at(path)
    }

    pub fn save_at(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        atomic_write(path, &json)
    }

    pub fn is_empty(&self) -> bool {
        self.registry_originals.is_empty()
            && self.service_originals.is_empty()
            && self.task_originals.is_empty()
            && self.power_value_originals.is_empty()
            && self.original_power_plan_guid.is_none()
            && self.original_power_overlay_guid.is_none()
            && self.original_network.is_empty()
            && self.original_tcp_autotuning.is_none()
            && self.msi_originals.is_empty()
            && self.nvidia_backup_path.is_none()
            && self.hibernation_was_on.is_none()
            && self.dynamic_tick_original.is_none()
    }

    /// Records the current value (first one wins, saved to disk), then writes the new one.
    pub fn write_reg(&mut self, io: &impl RegIo, key: &RegKey, value: &RegOriginalValue) -> Result<(), String> {
        let current = io.read(key)?;
        let id = key.journal_key();
        if let std::collections::btree_map::Entry::Vacant(e) = self.registry_originals.entry(id) {
            e.insert(current.clone());
            self.save()?;
        }
        if current == *value { Ok(()) } else { io.write(key, value) }
    }

    /// Puts back the recorded value and forgets it. `false` when Tear never changed this key.
    pub fn restore_reg(&mut self, io: &impl RegIo, key: &RegKey) -> Result<bool, String> {
        let id = key.journal_key();
        let Some(original) = self.registry_originals.get(&id) else { return Ok(false) };
        io.write(key, original)?;
        self.registry_originals.remove(&id);
        self.save()?;
        Ok(true)
    }

    /// Like [`Self::write_reg`]. A plan that never stored the setting has nothing to read, so the
    /// Windows default is recorded instead.
    pub fn write_power(&mut self, io: &impl PowerIo, key: &PowerKey, value: u32) -> Result<(), String> {
        let current = io.read(key).ok();
        let id = key.journal_key();
        let mut added = false;
        if !self.power_value_originals.contains_key(&id)
            && let Some(original) = current.or_else(|| crate::sys::power_win::known_default(key.setting))
        {
            self.power_value_originals.insert(id.clone(), original);
            added = true;
            self.save()?;
        }
        if current == Some(value) {
            return Ok(());
        }
        let result = io.write(key, value);
        // The write can fail after the value was stored (when re-applying the plan). Then the
        // record has to stay, or the change could not be undone.
        if result.is_err() && added && io.read(key).ok() == current {
            self.power_value_originals.remove(&id);
            self.save()?;
        }
        result
    }

    /// Restores one setting in every scheme Tear changed it in, skipping schemes that no longer
    /// exist. Returns how many values were put back.
    pub fn restore_power(&mut self, io: &impl PowerIo, subgroup: u128, setting: u128) -> Result<usize, String> {
        let keys: Vec<(String, PowerKey, u32)> = self
            .power_value_originals
            .iter()
            .filter_map(|(id, v)| Some((id.clone(), PowerKey::parse(id)?, *v)))
            .filter(|(_, k, _)| k.subgroup == subgroup && k.setting == setting)
            .collect();
        let mut restored = 0;
        for (id, key, original) in keys {
            if io.scheme_exists(key.scheme) {
                io.write(&key, original)?;
                restored += 1;
            }
            self.power_value_originals.remove(&id);
        }
        self.save()?;
        Ok(restored)
    }
}

/// Writes through a temporary file so an interrupted save leaves the previous one intact.
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let fail = |e: std::io::Error| format!("{} could not be saved: {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(fail)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let mut file = std::fs::File::create(&tmp).map_err(fail)?;
    file.write_all(bytes).and_then(|()| file.sync_all()).map_err(fail)?;
    drop(file);
    // On Windows this is MoveFileEx with MOVEFILE_REPLACE_EXISTING.
    std::fs::rename(&tmp, path).map_err(fail)
}

/// Machine state (`%LOCALAPPDATA%\Tear`): must not roam to another PC.
pub fn machine_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Tear"))
}

/// User preferences, sounds and profile overrides (`%APPDATA%\Tear`).
pub fn user_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Tear"))
}

/// A user-supplied profile: `%APPDATA%\Tear\profiles`, then `profiles` beside the exe.
pub fn find_profile(file: &str) -> Option<Vec<u8>> {
    let beside_exe = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    [user_dir(), beside_exe]
        .into_iter()
        .flatten()
        .find_map(|dir| std::fs::read(dir.join("profiles").join(file)).ok())
        .filter(|bytes| !bytes.is_empty())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserSettings {
    pub sound_enabled: bool,
    pub sound_volume: f32,
    pub ecoqos_targets: Vec<String>,
    /// EcoQoS is not stored by Windows, so Tear remembers whether to keep applying it.
    pub ecoqos_enabled: bool,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            sound_enabled: true,
            sound_volume: 0.45,
            ecoqos_targets: [
                "Discord.exe", "Spotify.exe", "chrome.exe", "msedge.exe", "brave.exe",
                "EpicGamesLauncher.exe", "steamwebhelper.exe",
            ]
            .map(String::from)
            .to_vec(),
            ecoqos_enabled: false,
        }
    }
}

impl UserSettings {
    pub fn load() -> Self {
        user_dir()
            .and_then(|d| std::fs::read(d.join("settings.json")).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        if !crate::sys::live() {
            return Ok(());
        }
        let path = user_dir().ok_or("No settings folder")?.join("settings.json");
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        atomic_write(&path, &json)
    }
}

/// Undoes everything in the journal. What could not be undone stays recorded, so Revert All can
/// be tried again; the journal is only empty once every original is back.
#[cfg(windows)]
pub fn revert_all_tweaks(journal: &mut BackupJournal) -> Result<usize, String> {
    use crate::sys::{network_win, nvidia_win, power_win, reg_win, services_win, tweaks_win};
    let mut undone = 0;
    let mut problems: Vec<String> = Vec::new();
    let mut note = |r: Result<usize, String>, undone: &mut usize| match r {
        Ok(n) => *undone += n,
        Err(e) => problems.push(e),
    };

    note(network_win::reset_network(journal), &mut undone);
    note(tweaks_win::revert_hibernation(journal), &mut undone);
    note(tweaks_win::revert_dynamic_tick(journal), &mut undone);
    // Before the plain registry pass below, because the adapter has to restart afterwards.
    note(network_win::set_interrupt_moderation_off(false, journal).map(|()| 0), &mut undone);
    let keys: Vec<RegKey> = journal.registry_originals.keys().filter_map(|k| RegKey::parse(k)).collect();
    for key in keys {
        note(journal.restore_reg(&reg_win::WinReg, &key).map(usize::from), &mut undone);
    }
    tweaks_win::refresh_session_settings();
    let services: Vec<String> = journal.service_originals.keys().cloned().collect();
    for name in services {
        note(services_win::restore_service(&name, journal).map(usize::from), &mut undone);
    }
    let tasks: Vec<String> = journal.task_originals.keys().cloned().collect();
    for task in tasks {
        note(reg_win::restore_task(journal, &task).map(usize::from), &mut undone);
    }
    note(tweaks_win::revert_msi(journal), &mut undone);
    let powers: Vec<PowerKey> = journal.power_value_originals.keys().filter_map(|k| PowerKey::parse(k)).collect();
    for key in powers {
        note(journal.restore_power(&power_win::WinPower, key.subgroup, key.setting), &mut undone);
    }
    note(power_win::revert_power_plan(journal).map(usize::from), &mut undone);
    note(nvidia_win::revert_nvidia_profile(journal).map(usize::from), &mut undone);
    journal.save()?;
    match problems.first() {
        None => Ok(undone),
        Some(first) => Err(format!("{undone} reverted, {} left: {first}", problems.len())),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[derive(Default)]
    struct FakeReg {
        values: RefCell<BTreeMap<String, RegOriginalValue>>,
        refuse_writes: bool,
    }

    impl RegIo for FakeReg {
        fn read(&self, key: &RegKey) -> Result<RegOriginalValue, String> {
            Ok(self.values.borrow().get(&key.journal_key()).cloned().unwrap_or(RegOriginalValue::Absent))
        }
        fn write(&self, key: &RegKey, value: &RegOriginalValue) -> Result<(), String> {
            if self.refuse_writes {
                return Err("denied".into());
            }
            let mut values = self.values.borrow_mut();
            match value {
                RegOriginalValue::Absent => values.remove(&key.journal_key()),
                v => values.insert(key.journal_key(), v.clone()),
            };
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakePower {
        values: RefCell<BTreeMap<String, u32>>,
        deleted: RefCell<Vec<u128>>,
        refuse_writes: bool,
    }

    impl PowerIo for FakePower {
        fn read(&self, key: &PowerKey) -> Result<u32, String> {
            self.values.borrow().get(&key.journal_key()).copied().ok_or_else(|| "error 2".into())
        }
        fn write(&self, key: &PowerKey, value: u32) -> Result<(), String> {
            if self.refuse_writes {
                return Err("denied".into());
            }
            self.values.borrow_mut().insert(key.journal_key(), value);
            Ok(())
        }
        fn scheme_exists(&self, scheme: u128) -> bool {
            !self.deleted.borrow().contains(&scheme)
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tear-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn backup_journal_preserves_first_original_and_reverts_cleanly() {
        use RegOriginalValue::*;
        let dir = temp_dir("journal");
        let path = dir.join("backups").join("journal.json");
        let io = FakeReg::default();
        let originals = [
            (RegKey::new(Hive::Hklm, r"SOFTWARE\A", "dword"), Dword(7)),
            (RegKey::new(Hive::Hkcu, r"Software\A", "text"), String("before".into())),
            (RegKey::new(Hive::Hkcu, r"Software\A", "expand"), ExpandSz("%TEMP%".into())),
            (RegKey::new(Hive::Hklm, r"SOFTWARE\A", "bytes"), Binary(vec![0, 1, 255])),
            (RegKey::new(Hive::Hklm, r"SOFTWARE\A", r"C:\with\slashes"), Qword(1 << 40)),
            (RegKey::new(Hive::Hkcu, r"Software\New", "missing"), Absent),
        ];
        for (key, value) in &originals {
            io.write(key, value).unwrap();
        }
        let before = io.values.borrow().clone();

        // Two rounds: the second must not record Tear's own value as the original.
        let mut journal = BackupJournal::load_at(&path).unwrap();
        for round in 1..=2 {
            for (key, _) in &originals {
                journal.write_reg(&io, key, &Dword(100 + round)).unwrap();
            }
        }
        journal.save_at(&path).unwrap();

        // Reverting works from disk alone, as after a restart.
        let mut journal = BackupJournal::load_at(&path).unwrap();
        for (key, value) in &originals {
            assert_eq!(journal.registry_originals[&key.journal_key()], *value);
            assert_eq!(RegKey::parse(&key.journal_key()).as_ref(), Some(key));
            assert!(journal.restore_reg(&io, key).unwrap());
            assert!(!journal.restore_reg(&io, key).unwrap(), "nothing left to restore");
        }
        assert_eq!(*io.values.borrow(), before);
        assert!(journal.is_empty());

        // A failed restore stays recorded so it can be tried again.
        let key = &originals[0].0;
        journal.write_reg(&io, key, &Dword(1)).unwrap();
        let locked = FakeReg { values: RefCell::new(io.values.borrow().clone()), refuse_writes: true };
        assert!(journal.restore_reg(&locked, key).is_err());
        assert_eq!(journal.registry_originals[&key.journal_key()], Dword(7));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn journal_atomic_save_survives_partial_write() {
        let dir = temp_dir("atomic");
        let path = dir.join("journal.json");
        let mut journal = BackupJournal::default();
        journal.service_originals.insert("SysMain".into(), 2);
        journal.save_at(&path).unwrap();

        // An interrupted save leaves half a temporary file and the previous journal.
        let tmp = dir.join("journal.json.tmp");
        std::fs::write(&tmp, b"{ \"service_originals\": { \"Sys").unwrap();
        assert_eq!(BackupJournal::load_at(&path).unwrap().service_originals["SysMain"], 2);

        // The next save replaces both.
        journal.service_originals.insert("WSearch".into(), 3);
        journal.save_at(&path).unwrap();
        assert!(!tmp.exists());
        assert_eq!(BackupJournal::load_at(&path).unwrap().service_originals.len(), 2);

        // A damaged journal is an error, never silently an empty one.
        std::fs::write(&path, b"{ nope").unwrap();
        assert!(BackupJournal::load_at(&path).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn power_value_backup_roundtrip() {
        let io = FakePower::default();
        let key = |scheme| PowerKey { scheme, subgroup: 0xAB, setting: 0xCD };
        let (one, two, gone) = (key(1), key(2), key(3));
        assert_eq!(PowerKey::parse(&one.journal_key()), Some(one));
        for (k, v) in [(one, 5), (two, 50), (gone, 9)] {
            io.write(&k, v).unwrap();
        }
        let mut journal = BackupJournal::default();
        for value in [100, 0] {
            for k in [one, two, gone] {
                journal.write_power(&io, &k, value).unwrap();
            }
        }
        assert_eq!(io.read(&one), Ok(0));
        io.values.borrow_mut().remove(&gone.journal_key());
        io.deleted.borrow_mut().push(gone.scheme);
        assert_eq!(journal.restore_power(&io, 0xAB, 0xCD), Ok(2));
        assert_eq!((io.read(&one), io.read(&two)), (Ok(5), Ok(50)));
        assert!(io.read(&gone).is_err(), "a deleted plan must not come back");
        assert!(journal.is_empty());
    }

    /// A plan that inherits a setting has no value of its own to read (error 2).
    #[test]
    fn inherited_power_value_is_written_and_reverts_to_the_default() {
        use crate::sys::power_win::{SUB_USB, USB_SELECTIVE_SUSPEND};
        let key = PowerKey { scheme: 1, subgroup: SUB_USB, setting: USB_SELECTIVE_SUSPEND };
        let mut journal = BackupJournal::default();

        let locked = FakePower { refuse_writes: true, ..FakePower::default() };
        assert!(journal.write_power(&locked, &key, 0).is_err());
        assert!(journal.is_empty(), "nothing changed, so there is nothing to undo");

        let io = FakePower::default();
        assert!(io.read(&key).is_err());
        journal.write_power(&io, &key, 0).unwrap();
        assert_eq!(io.read(&key), Ok(0));
        assert_eq!(journal.restore_power(&io, SUB_USB, USB_SELECTIVE_SUSPEND), Ok(1));
        assert_eq!(io.read(&key), Ok(1));
        assert!(journal.is_empty());
    }

    /// Runs the real write paths. They must report success and leave this PC as it was.
    #[test]
    fn mutators_do_nothing_when_not_live() {
        use crate::sys::{power_win, reg_win::WinReg, run_hidden};
        assert!(!crate::sys::live());
        let key = RegKey::new(Hive::Hkcu, r"Software\TearDryRunProbe", "probe");
        WinReg.write(&key, &RegOriginalValue::Dword(1)).unwrap();
        assert_eq!(WinReg.read(&key), Ok(RegOriginalValue::Absent));

        let plan = power_win::active_scheme();
        let mut journal = BackupJournal::default();
        power_win::apply_power_plan(&mut journal).unwrap();
        assert_eq!(power_win::active_scheme(), plan);

        let probe = std::env::temp_dir().join(format!("tear-dry-run-{}", std::process::id()));
        run_hidden("cmd.exe", &["/C", "mkdir", &probe.to_string_lossy()]).unwrap();
        assert!(!probe.exists());
    }
}
