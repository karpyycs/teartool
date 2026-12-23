//! What the UI and the worker tell each other. Shared with the web sandbox, which has no worker.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::network_test::DnsPresetId;
use crate::sys::backup::UserSettings;
use crate::sys::cleanup_win::StorageInfo;
use crate::sys::startup_win::StartupEntry;

/// Cards the Home button turns on. Anything with a warning, anything that lowers security and
/// anything people notice missing stays a choice of its own on the General tab.
/// The power plan comes first, so the power settings after it land in the plan that stays.
pub const OPTIMIZE_PRESET: &[&str] = &[
    "power-plan", "cpu-energy", "core-parking", "usb-power-saving", "usb3-link-power", "pcie-aspm", "disk-sleep",
    "win32-priority", "process-count", "game-thread-priority", "game-dvr", "game-mode", "windowed-optimizations",
    "ssd-trim", "last-access", "startup-delay", "menu-delay", "tcp-ack",
    "browser-background", "widgets", "delivery-optimization", "silent-app-installs", "winsat-benchmark",
    "offline-maps", "troubleshooter-scans", "usage-insights", "sqm-telemetry", "feedback-tasks", "etw-autologgers",
    "windows-telemetry", "windows-ai-tasks", "advertising-id", "activity-history", "tailored-experiences",
    "typing-data", "voice-activation", "media-tracking", "local-search-box", "system-nudges", "start-menu-ads",
    "sticky-keys", "update-restarts",
];

/// These trade battery life and heat for speed, so Optimize leaves them alone on a laptop.
const DESKTOP_ONLY: [&str; 3] = ["power-plan", "cpu-energy", "core-parking"];

/// Services Optimize turns off as well: they only report to Microsoft or watch old programs.
pub const OPTIMIZE_SERVICES: [&str; 2] = ["diagtrack", "pcasvc"];

/// The cards Optimize turns on for this kind of PC.
pub fn optimize_preset(laptop: bool) -> impl Iterator<Item = &'static str> + Clone {
    OPTIMIZE_PRESET.iter().copied().filter(move |id| !laptop || !DESKTOP_ONLY.contains(id))
}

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
    /// On, but not because of Tear. Turning these off goes back to the Windows default.
    pub already_set: BTreeSet<&'static str>,
    pub needs_admin: BTreeSet<&'static str>,
    pub blocked: BTreeMap<&'static str, &'static str>,
    pub notes: BTreeMap<&'static str, &'static str>,
    /// Runs on a battery at times; see [`optimize_preset`].
    pub laptop: bool,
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
    /// `restart`: something it turned on only starts working after a restart.
    OptimizeDone { applied: usize, wanted: usize, needs_admin: bool, restart: bool, error: Option<String> },
    Startup(Vec<StartupEntry>),
    StartupIcon { id: String, width: u32, height: u32, rgba: Vec<u8> },
    StartupChanged { id: String, enabled: bool, error: Option<String> },
    /// The elevated copy is running (or the user declined).
    Relaunched(Result<(), String>),
    Reverted(Result<usize, String>),
}
