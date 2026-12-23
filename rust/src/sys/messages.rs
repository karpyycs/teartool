//! What the UI and the worker tell each other. Shared with the web sandbox, which has no worker.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::network_test::DnsPresetId;
use crate::sys::backup::UserSettings;
use crate::sys::cleanup_win::StorageInfo;
use crate::sys::startup_win::StartupEntry;

/// Safe, broadly useful cards the Home button turns on.
pub const OPTIMIZE_PRESET: [&str; 9] = [
    "game-dvr", "game-mode", "windowed-optimizations", "delivery-optimization", "silent-app-installs",
    "usb-power-saving", "winsat-benchmark", "ssd-trim", "pcie-aspm",
];

pub enum Job {
    SetTweak { id: &'static str, on: bool },
    /// Unit ids and whether each should be disabled.
    SetServices(Vec<(&'static str, bool)>),
    ResetServices,
    SetDefender(bool),
    Cleanup { shader_caches: bool },
    SetDns(DnsPresetId),
    NetOptimize,
    NetReset,
    HomeOptimize,
    RelaunchAsAdmin,
    RevertAll,
    SetStartup { entry: Box<StartupEntry>, enabled: bool },
    SaveSettings(UserSettings),
}

/// What a service row shows besides on and off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitNote {
    Missing,
    Protected,
    /// Tear disabled it and Windows turned it back on.
    Reenabled,
}

#[derive(Default)]
pub struct GeneralState {
    pub on: BTreeSet<&'static str>,
    /// On, but not because of Tear, so there is nothing to undo.
    pub already_set: BTreeSet<&'static str>,
    pub needs_admin: BTreeSet<&'static str>,
    pub blocked: BTreeMap<&'static str, &'static str>,
    pub notes: BTreeMap<&'static str, &'static str>,
}

pub struct ServicesState {
    pub disabled: BTreeSet<&'static str>,
    pub notes: BTreeMap<&'static str, UnitNote>,
    /// Tear changed at least one service, so there is something to reset.
    pub changed_by_tear: bool,
}

/// `answered` marks the reply to a job, as opposed to a refresh nobody clicked for. In a dry run
/// a reply carries no state, so the UI keeps showing what was clicked.
pub enum Event {
    Admin(bool),
    General(GeneralState),
    /// The tweak's real state afterwards, and why it could not be changed if it failed.
    Tweak { id: &'static str, on: bool, already_set: bool, error: Option<String> },
    Services { state: Option<ServicesState>, answered: bool, error: Option<String> },
    Defender { disabled: Option<bool>, blocked: bool, answered: bool, error: Option<String> },
    Storage(StorageInfo),
    CleanupDone { freed_bytes: u64 },
    Dns { active: Option<DnsPresetId>, error: Option<String> },
    NetOptimized { on: bool },
    NetDone { reset: bool, error: Option<String> },
    OptimizeDone { applied: usize, wanted: usize, needs_admin: bool, error: Option<String> },
    Startup(Vec<StartupEntry>),
    StartupIcon { id: String, width: u32, height: u32, rgba: Vec<u8> },
    StartupChanged { id: String, enabled: bool, error: Option<String> },
    /// The elevated copy is running (or the user declined).
    Relaunched(Result<(), String>),
    Reverted(Result<usize, String>),
}
