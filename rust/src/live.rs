//! Connects the UI state to the worker that changes Windows ([`crate::sys::engine`]).
//!
//! Every action flips the UI at once and queues a job. The worker answers with what Windows
//! actually ended up doing, and [`TearState::drain_engine`] corrects the UI if that differs.
//! Without a worker (tests and previews) `state.rs` simulates the same flows.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use rune::Tx;

use crate::data::debloat_apps::AppCategory;
use crate::data::general_tweaks::GENERAL_TWEAKS;
use crate::data::network_test::{DnsPresetId, NetworkTestSnapshot};
use crate::data::services::{ServiceSubgroup, SubgroupState, WindowsServiceUnit, subgroup_state};
use crate::data::telemetry::StorageSegment;
use crate::state::{TearState, dissolve_featured_sweeps, push_featured_sweep};
use crate::sys::audio::{Audio, SoundCue};
use crate::sys::backup::UserSettings;
use crate::sys::cleanup_win::StorageInfo;
use crate::sys::engine::{Engine, Event, Job, UnitNote};
use crate::sys::messages::{OPTIMIZE_SERVICES, optimize_preset};
use crate::sys::startup_win::StartupEntry;
use crate::ui::MorphPhase;

const TOAST_SECS: f64 = 3.2;
const TOAST_ENTER_SECS: f64 = 0.46;
const TOAST_EXIT_SECS: f64 = 0.24;
/// The warning sign pops in a beat after the toast and settles with a small wiggle.
const TOAST_ICON_SECS: f64 = 0.62;
/// How long "Revert All" waits for its second click.
const CONFIRM_SECS: f64 = 3.0;
/// How long a finished button shows its check mark before it can be used again.
const DONE_SECS: f64 = 2.6;
/// Long enough to reach for the button inside it.
const ADMIN_TOAST_SECS: f64 = 8.0;

pub struct Toast {
    pub text: String,
    pub error: bool,
    /// Offers to restart Tear as administrator.
    pub admin: bool,
    /// Negative until the first frame that shows it.
    started: f64,
    /// Replaced another toast that was still up, so it does not slide in again.
    swapped: bool,
}

/// How the toast is drawn this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ToastPose {
    pub alpha: f32,
    /// Downward shift in points.
    pub y: f32,
    pub scale: f32,
    pub icon_scale: f32,
    /// Icon rotation in radians.
    pub icon_tilt: f32,
}

/// Rises past 1 and settles back, like a light spring.
fn ease_out_back(t: f64) -> f64 {
    let u = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.2 * u.powi(3) + 1.2 * u.powi(2)
}

impl Toast {
    fn secs(&self) -> f64 {
        if self.admin { ADMIN_TOAST_SECS } else { TOAST_SECS }
    }
}

/// A timer started by a click handler, which does not know the current frame time.
#[derive(Clone, Copy, Default)]
struct Timer(Option<f64>);

impl Timer {
    fn start(&mut self) {
        self.0 = Some(-1.0);
    }

    /// True once, `secs` after it was started; keeps the window awake until then.
    fn fires(&mut self, now: f64, secs: f64, tx: &mut Tx) -> bool {
        let Some(started) = self.0 else { return false };
        let started = if started < 0.0 { now } else { started };
        self.0 = Some(started);
        let left = secs - (now - started);
        if left <= 0.0 {
            self.0 = None;
            return true;
        }
        tx.wake_after(Duration::from_secs_f64(left));
        false
    }
}

#[derive(Default)]
pub struct Live {
    pub engine: Option<Engine>,
    audio: Option<Audio>,
    pub settings: UserSettings,
    /// Running without administrator rights.
    pub limited: bool,
    pub toast: Option<Toast>,
    confirm_revert: Timer,
    clean_done: Timer,
    pub busy_reverting: bool,

    // General
    pub already_set: BTreeSet<&'static str>,
    pub needs_admin: BTreeSet<&'static str>,
    pub blocked: BTreeMap<&'static str, &'static str>,
    pub notes: BTreeMap<&'static str, &'static str>,
    /// Optimize skips a few cards on a laptop.
    pub laptop: bool,
    /// Jobs still queued per card; an older answer must not undo a newer click.
    tweaks_pending: BTreeMap<&'static str, u32>,

    // Services
    pub unit_notes: BTreeMap<&'static str, UnitNote>,
    pub services_changed: bool,
    services_pending: u32,
    /// Switch keys held in the middle pending detent while a services click waits for Windows.
    pub pending_service_switches: Vec<String>,
    defender_pending: u32,
    /// Tamper Protection stopped the last attempt to turn Defender off.
    pub defender_blocked: bool,

    // Home, networking and startup apps
    storage: Option<StorageInfo>,
    pub clean_shader_caches: bool,
    /// The adapter uses DNS servers that are not one of the presets.
    pub custom_dns: bool,
    pub startup: Vec<StartupEntry>,
    pub uninstall_requested: usize,
}

impl Live {
    pub fn revert_armed(&self) -> bool {
        self.confirm_revert.0.is_some()
    }

    fn send(&self, job: Job) {
        if let Some(engine) = &self.engine {
            engine.send(job);
        }
    }
}

fn settle(pending: &mut u32) -> bool {
    *pending = pending.saturating_sub(1);
    *pending == 0
}

impl TearState {
    /// Keeps the sample data and adds what only a real PC would report.
    #[cfg(not(windows))]
    pub fn start_sandbox(&mut self) {
        self.live.audio = Some(Audio::start());
        #[cfg(not(windows))]
        self.debloat_icons.extend(crate::icons::sample_app_icons().map(|(id, icon)| (id.to_string(), icon)));
        self.live.startup = [
            ("Discord", r"%LocalAppData%\Discord\Update.exe --processStart Discord.exe", true),
            ("NVIDIA App", r"C:\Program Files\NVIDIA Corporation\NVIDIA App\CEF\NVIDIA App.exe", true),
            ("Spotify", r"%AppData%\Spotify\Spotify.exe --autostart --minimized", false),
            ("Steam", r"C:\Program Files (x86)\Steam\steam.exe -silent", true),
        ]
        .map(|(name, command, enabled)| StartupEntry {
            id: name.to_lowercase().replace(' ', "-"),
            name: name.to_string(),
            command: command.to_string(),
            enabled,
            machine: false,
        })
        .to_vec();
    }

    /// What a finished Optimize run leaves behind when there is no worker to report it.
    pub fn finish_sandbox_optimize(&mut self) {
        for id in optimize_preset(false) {
            self.show_tweak(id, true);
        }
        self.disabled_units.extend(OPTIMIZE_SERVICES);
        self.net_optimized = true;
        self.net_optimize_phase = MorphPhase::Success;
        self.bump_general_body();
        self.bump_services_body();
        self.play_sound(SoundCue::Success);
        let count = optimize_preset(false).count();
        self.toast(format!("{count} of {count} optimizations on. Restart Windows to finish"));
    }

    /// Revert All without a worker: every switch, list and button goes back to where it started.
    pub fn reset_sandbox(&mut self) {
        let fresh = TearState::default();
        for tweak in GENERAL_TWEAKS {
            self.show_tweak(tweak.id, false);
        }
        self.reset_services();
        self.restore_debloat_apps();
        for i in 0..self.live.startup.len() {
            // Only Spotify starts switched off.
            if self.live.startup[i].enabled == (self.live.startup[i].id == "spotify") {
                let id = self.live.startup[i].id.clone();
                self.begin_switch_anim(&format!("startup-switch-{id}"), self.live.startup[i].enabled);
                self.live.startup[i].enabled = id != "spotify";
            }
        }
        self.disk_segments = fresh.disk_segments;
        self.glide_disk_to_segments();
        self.optimize_phase = MorphPhase::Idle;
        self.optimize_started_at = None;
        self.optimize_sweep_env = 0.0;
        self.disk_clean_phase = MorphPhase::Idle;
        self.disk_clean_started_at = None;
        self.live.clean_done = Timer::default();
        self.net_snapshot = fresh.net_snapshot;
        self.net_test_started_at = None;
        self.net_profile = None;
        self.net_optimized = false;
        self.net_optimize_phase = MorphPhase::Idle;
        self.net_optimize_started_at = None;
        self.net_dns = fresh.net_dns;
        self.bump_general_body();
        self.bump_debloat_body();
        self.play_sound(SoundCue::Success);
        self.toast("Demo reset to defaults");
    }

    /// Starts the worker and the sound thread, and drops the sample data: everything shown from
    /// here on is read from this PC.
    #[cfg(windows)]
    pub fn start_engine(&mut self) {
        self.live.settings = UserSettings::load();
        self.live.audio = Some(Audio::start());
        self.live.engine = Some(Engine::start(self.live.settings.clone()));
        self.general_enabled.clear();
        self.disabled_units.clear();
        self.service_badge_anims.clear();
        self.debloat_apps.clear();
        self.disk_segments.clear();
        self.sync_disk_vectors();
        self.disk_displayed_used_gb = 0.0;
        self.net_dns = DnsPresetId::Auto;
    }

    pub fn play_sound(&self, cue: SoundCue) {
        if let Some(audio) = &self.live.audio
            && self.live.settings.sound_enabled
        {
            audio.play(cue, self.live.settings.sound_volume);
        }
    }

    fn show_toast(&mut self, text: String, error: bool) {
        let swapped = self.toast_pose().alpha > 0.95;
        self.live.toast = Some(Toast { text, error, admin: false, started: -1.0, swapped });
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.show_toast(text.into(), false);
    }

    pub fn fail(&mut self, text: impl Into<String>) {
        self.play_sound(SoundCue::Error);
        self.show_toast(text.into(), true);
    }

    /// Explains a refused action and offers the way around it.
    fn ask_admin(&mut self) {
        self.fail("This needs administrator rights");
        self.offer_admin();
    }

    fn offer_admin(&mut self) {
        if let Some(toast) = &mut self.live.toast {
            toast.admin = true;
        }
    }

    pub fn toast_pose(&self) -> ToastPose {
        let Some(toast) = &self.live.toast else { return ToastPose::default() };
        let t = if toast.started < 0.0 { 0.0 } else { self.now - toast.started };
        let enter = if toast.swapped { 1.0 } else { (t / TOAST_ENTER_SECS).clamp(0.0, 1.0) };
        let rise = ease_out_back(enter);
        // Accelerates away: slow to leave, quick to be gone.
        let leave = (1.0 - (toast.secs() - t) / TOAST_EXIT_SECS).clamp(0.0, 1.0).powi(2);
        let icon = ((t - 0.10) / TOAST_ICON_SECS).clamp(0.0, 1.0);
        ToastPose {
            alpha: ((enter * 2.6).min(1.0) * (1.0 - leave)) as f32,
            y: (22.0 * (1.0 - rise) + 12.0 * leave) as f32,
            scale: (0.94 + 0.06 * rise - 0.04 * leave) as f32,
            icon_scale: (0.4 + 0.6 * ease_out_back(icon * 1.8)) as f32,
            icon_tilt: (0.24 * (icon * 15.0).sin() * (1.0 - icon).powi(2)) as f32,
        }
    }

    // ------------------------------------------------------------------ actions

    /// Queues a General card change. `false` means it was refused and the switch stays put.
    pub fn queue_tweak(&mut self, id: &'static str, on: bool) -> bool {
        if self.live.engine.is_none() {
            return true;
        }
        if let Some(why) = self.live.blocked.get(id).copied() {
            self.fail(why);
            return false;
        }
        if self.live.needs_admin.contains(id) {
            self.ask_admin();
            return false;
        }
        *self.live.tweaks_pending.entry(id).or_default() += 1;
        self.live.send(Job::SetTweak { id, on });
        true
    }

    /// The subset of `units` that a click can change, and queues it. Services that are missing,
    /// protected or already in that state are left out.
    pub fn queue_services(&mut self, units: Vec<&'static WindowsServiceUnit>, disable: bool) -> Vec<&'static str> {
        let single = units.len() == 1;
        let mut ids = Vec::new();
        for unit in units {
            match self.live.unit_notes.get(unit.id) {
                Some(UnitNote::Missing) if single => {
                    self.fail(format!("{} is not installed on this PC", unit.display_name));
                }
                Some(UnitNote::Protected) if single => {
                    self.fail(format!("{} is protected by Windows", unit.display_name));
                }
                Some(UnitNote::Missing | UnitNote::Protected) => {}
                _ if self.disabled_units.contains(unit.id) == disable => {}
                _ => ids.push(unit.id),
            }
        }
        if self.live.engine.is_none() || ids.is_empty() {
            return ids;
        }
        if self.live.limited {
            self.ask_admin();
            return Vec::new();
        }
        self.live.services_pending += 1;
        self.live.send(Job::SetServices(ids.iter().map(|id| (*id, disable)).collect()));
        ids
    }

    /// Queues a Defender change; `false` when it was refused.
    pub fn queue_defender(&mut self, disable: bool) -> bool {
        self.live.defender_blocked = false;
        if self.live.engine.is_none() {
            return true;
        }
        if self.live.limited {
            self.ask_admin();
            return false;
        }
        self.live.defender_pending += 1;
        self.live.send(Job::SetDefender(disable));
        true
    }

    /// `true` when the worker took the job over from the simulated flow.
    pub fn queue_services_reset(&mut self) -> bool {
        if self.live.engine.is_none() {
            return false;
        }
        if self.live.limited {
            self.ask_admin();
        } else {
            self.live.services_pending += 1;
            self.live.send(Job::ResetServices);
        }
        true
    }

    pub fn queue_optimize(&mut self) {
        self.live.send(Job::HomeOptimize);
    }

    pub fn queue_cleanup(&mut self) {
        self.live.send(Job::Cleanup { shader_caches: self.live.clean_shader_caches });
    }

    /// Shared start of the two network jobs. `false` when refused.
    fn network_allowed(&mut self) -> bool {
        if self.live.limited {
            self.ask_admin();
            return false;
        }
        true
    }

    pub fn queue_net_optimize(&mut self) {
        if self.network_allowed() {
            self.net_optimize_phase = MorphPhase::Loading;
            self.toast("Your connection may drop for a few seconds");
            self.live.send(Job::NetOptimize);
        }
    }

    pub fn queue_net_reset(&mut self) {
        if self.network_allowed() {
            self.net_reset_phase = MorphPhase::Loading;
            self.toast("Your connection may drop for a few seconds");
            self.live.send(Job::NetReset);
        }
    }

    pub fn select_dns(&mut self, dns: DnsPresetId) {
        if self.live.engine.is_some() {
            if !self.network_allowed() {
                return;
            }
            self.live.custom_dns = false;
            self.live.send(Job::SetDns(dns));
        }
        self.net_dns = dns;
    }

    pub fn toggle_startup(&mut self, id: &str) {
        let Some(i) = self.live.startup.iter().position(|e| e.id == id) else { return };
        let sw_key = format!("startup-switch-{id}");
        if self.is_switch_pending(&sw_key) {
            return;
        }
        if self.live.startup[i].machine && self.live.limited {
            return self.ask_admin();
        }
        let entry = self.live.startup[i].clone();
        let enabled = !entry.enabled;
        if self.live.engine.is_some() {
            self.play_sound(if enabled { SoundCue::SwitchOn } else { SoundCue::SwitchOff });
            self.begin_switch_pending(&sw_key, entry.enabled);
            self.live.send(Job::SetStartup { entry: Box::new(entry), enabled });
            self.bump_debloat_body();
            return;
        }
        self.play_sound(if enabled { SoundCue::SwitchOn } else { SoundCue::SwitchOff });
        self.begin_switch_anim(&sw_key, entry.enabled);
        self.live.startup[i].enabled = enabled;
        self.live.send(Job::SetStartup { entry: Box::new(entry), enabled });
        self.bump_debloat_body();
    }

    pub fn relaunch_as_admin(&mut self) {
        self.live.send(Job::RelaunchAsAdmin);
    }

    /// The first click arms it, a second one within a few seconds reverts everything.
    pub fn press_revert_all(&mut self) {
        if self.live.busy_reverting {
            return;
        }
        if !self.live.revert_armed() {
            self.live.confirm_revert.start();
            self.toast("Click again to undo everything Tear changed");
            return;
        }
        self.live.confirm_revert.0 = None;
        if crate::sys::SANDBOX {
            return self.reset_sandbox();
        }
        if self.live.limited {
            return self.ask_admin();
        }
        self.live.busy_reverting = self.live.engine.is_some();
        self.toast("Reverting everything Tear changed…");
        self.live.send(Job::RevertAll);
    }

    pub fn open_security_settings(&mut self) {
        // Opening the page can take a moment, which must not be spent on the UI thread.
        #[cfg(windows)]
        std::thread::spawn(|| crate::sys::admin::shell_open("windowsdefender://threatsettings"));
    }

    pub fn toggle_sound(&mut self) {
        self.live.settings.sound_enabled = !self.live.settings.sound_enabled;
        self.live.send(Job::SaveSettings(self.live.settings.clone()));
        self.play_sound(SoundCue::SwitchOn);
    }

    // ------------------------------------------------------------------ derived state

    /// Every card Optimize can turn on here is on.
    pub fn is_optimize_preset_applied(&self) -> bool {
        let mut usable = optimize_preset(self.live.laptop).filter(|id| !self.live.blocked.contains_key(id)).peekable();
        usable.peek().is_some() && usable.all(|id| self.general_enabled.contains(id))
    }

    /// Keeps the Home button on "Optimized" for as long as that is true.
    pub fn sync_optimize_phase(&mut self) {
        if !(self.live.engine.is_some() || crate::sys::SANDBOX) || self.optimize_phase == MorphPhase::Loading {
            return;
        }
        self.optimize_phase =
            if self.is_optimize_preset_applied() { MorphPhase::Success } else { MorphPhase::Idle };
    }

    /// Units a subgroup switch acts on: installed here, and not locked by Windows.
    pub fn changeable_units(&self, sub: &ServiceSubgroup) -> Vec<&'static WindowsServiceUnit> {
        sub.units
            .iter()
            .filter(|u| !matches!(self.live.unit_notes.get(u.id), Some(UnitNote::Missing | UnitNote::Protected)))
            .collect()
    }

    /// Like [`subgroup_state`], counting only units that exist on this PC and can change.
    pub fn service_group_state(&self, sub: &ServiceSubgroup) -> (SubgroupState, usize, usize) {
        let noted = sub.units.iter().filter_map(|u| self.live.unit_notes.get(u.id));
        if !noted.clone().any(|n| matches!(n, UnitNote::Missing | UnitNote::Protected)) {
            return subgroup_state(sub, &self.disabled_units);
        }
        let units = self.changeable_units(sub);
        let disabled = units.iter().filter(|u| self.disabled_units.contains(u.id)).count();
        let state = if units.is_empty() {
            let all_missing = noted.filter(|n| **n == UnitNote::Missing).count() == sub.units.len();
            if all_missing { SubgroupState::Unavailable } else { SubgroupState::Active }
        } else if disabled == units.len() {
            SubgroupState::Disabled
        } else if disabled > 0 {
            SubgroupState::Partial
        } else {
            SubgroupState::Active
        };
        (state, disabled, units.len())
    }

    /// Rebuilds the storage bar from the last measurement and the scanned app sizes.
    pub fn refresh_disk_segments(&mut self) {
        let Some(info) = self.live.storage else { return };
        let app_mb: f32 = self
            .debloat_apps
            .iter()
            .filter(|a| a.category != AppCategory::Startup)
            .filter_map(|a| a.size_mb)
            .sum();
        let cache = (info.cache_mb / 1024.0).min(info.used_gb);
        let apps = (app_mb / 1024.0).min(info.used_gb - cache);
        self.disk_total_gb = info.total_gb.max(1.0);
        self.disk_segments = vec![
            StorageSegment { id: "system", label: "SYSTEM & FILES", gb: info.used_gb - cache - apps },
            StorageSegment { id: "apps", label: "APPS", gb: apps },
            StorageSegment { id: "cache", label: "CACHE", gb: cache },
        ];
        self.sync_disk_vectors();
        self.glide_disk_to_segments();
    }

    fn sync_disk_vectors(&mut self) {
        let n = self.disk_segments.len();
        for v in [&mut self.disk_displayed_gb, &mut self.disk_seg_from_gb, &mut self.disk_seg_to_gb] {
            v.resize(n, 0.0);
        }
        for v in [&mut self.disk_seg_dim, &mut self.disk_seg_dim_from, &mut self.disk_seg_dim_targets] {
            v.resize(n, 1.0);
        }
    }

    // ------------------------------------------------------------------ events

    /// Applies the worker's answers and runs the footer and toast timers.
    pub fn drain_engine(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        while let Some(event) = self.live.engine.as_ref().and_then(|e| e.events.try_recv().ok()) {
            self.apply_event(event, now, tx);
            changed = true;
        }
        if let Some(toast) = &mut self.live.toast {
            if toast.started < 0.0 {
                toast.started = now;
            }
            let t = now - toast.started;
            let secs = toast.secs();
            if t >= secs {
                self.live.toast = None;
                changed = true;
            } else if t < 0.10 + TOAST_ICON_SECS || t > secs - TOAST_EXIT_SECS {
                changed = true;
            } else {
                tx.wake_after(Duration::from_secs_f64(secs - TOAST_EXIT_SECS - t + 0.01));
            }
        }
        changed |= self.live.confirm_revert.fires(now, CONFIRM_SECS, tx);
        if self.live.clean_done.fires(now, DONE_SECS, tx) {
            self.disk_clean_phase = MorphPhase::Idle;
            changed = true;
        }
        changed
    }

    fn apply_event(&mut self, event: Event, now: f64, tx: &mut Tx) {
        match event {
            Event::Admin(admin) => self.live.limited = !admin,
            Event::General(state) => {
                for tweak in GENERAL_TWEAKS {
                    self.show_tweak(tweak.id, state.on.contains(tweak.id));
                }
                self.live.already_set = state.already_set;
                self.live.needs_admin = state.needs_admin;
                self.live.blocked = state.blocked;
                self.live.notes = state.notes;
                self.live.laptop = state.laptop;
                self.sync_optimize_phase();
                self.bump_general_body();
            }
            Event::Tweak { id, on, already_set, error } => self.tweak_answer(id, on, already_set, error, now),
            Event::Services { state, answered, error } => {
                let settled = if answered { settle(&mut self.live.services_pending) } else { self.live.services_pending == 0 };
                let before = if settled { Some(self.service_switch_roster()) } else { None };
                if let Some(state) = state {
                    self.live.unit_notes = state.notes;
                    self.live.services_changed = state.changed_by_tear;
                    if settled {
                        self.disabled_units = state.disabled;
                    }
                }
                if settled {
                    let before = before.unwrap_or_default();
                    let after = self.service_switch_roster();
                    for ((sw_key, final_checked), (_, before_checked)) in after.iter().zip(before.iter()) {
                        if self.is_switch_pending(sw_key) {
                            self.resolve_switch_pending(sw_key, *final_checked);
                        } else if *before_checked != *final_checked {
                            self.glide_switch_to(sw_key, *before_checked, *final_checked);
                        }
                    }
                    self.live.pending_service_switches.clear();
                }
                if let Some(e) = error {
                    self.fail(e);
                }
                self.bump_services_body();
            }
            Event::Defender { disabled, blocked, answered, error } => {
                let settled = if answered { settle(&mut self.live.defender_pending) } else { self.live.defender_pending == 0 };
                let confirmed = if blocked { false } else { disabled.unwrap_or(self.defender_disabled) };
                if blocked {
                    self.live.defender_blocked = true;
                    self.play_sound(SoundCue::Error);
                }
                if settled {
                    if confirmed != self.defender_disabled {
                        self.show_defender(confirmed);
                    }
                    self.resolve_switch_pending("service-defender-switch", confirmed);
                }
                if let Some(e) = error {
                    self.fail(e);
                }
                self.bump_services_body();
            }
            Event::Storage(info) => {
                self.live.storage = Some(info);
                self.refresh_disk_segments();
            }
            Event::CleanupDone { freed_bytes } => {
                self.disk_clean_phase = MorphPhase::Success;
                self.live.clean_done.start();
                self.play_sound(SoundCue::Success);
                let mb = freed_bytes as f32 / (1024.0 * 1024.0);
                if mb < 1.0 {
                    self.toast("Nothing left to clean up");
                } else {
                    self.toast(format!("Freed {}", crate::data::debloat_apps::format_app_size(Some(mb))));
                }
            }
            Event::Dns { active, error } => {
                self.live.custom_dns = active.is_none();
                self.net_dns = active.unwrap_or(DnsPresetId::Auto);
                if let Some(e) = error {
                    self.fail(e);
                }
            }
            Event::NetOptimized { on } => {
                self.net_optimized = on;
                self.net_optimize_phase = if on { MorphPhase::Success } else { MorphPhase::Idle };
            }
            Event::NetDone { reset, error } => {
                match (&error, reset) {
                    (None, false) => {
                        self.net_optimized = true;
                        self.net_optimize_phase = MorphPhase::Success;
                    }
                    (None, true) => {
                        self.net_snapshot = NetworkTestSnapshot::default();
                        self.net_reset_phase = MorphPhase::Success;
                        // Joins the simulated flow where it returns the button to idle.
                        self.net_reset_started_at = Some(now - 0.48);
                    }
                    (Some(_), false) => self.net_optimize_phase = MorphPhase::Idle,
                    (Some(_), true) => self.net_reset_phase = MorphPhase::Idle,
                }
                match error {
                    Some(e) => self.fail(e),
                    None => self.play_sound(SoundCue::Success),
                }
            }
            Event::OptimizeDone { applied, wanted, needs_admin, restart, error } => {
                self.optimize_started_at = None;
                self.optimize_sweep_env = 0.0;
                let applied_all = self.is_optimize_preset_applied();
                let all_ok = error.is_none() && !needs_admin && (applied >= wanted || applied_all);
                // Anything short of that goes back to "Run", so it can be tried again.
                self.optimize_phase = if all_ok || applied_all { MorphPhase::Success } else { MorphPhase::Idle };
                if all_ok {
                    self.wave_started_at = Some(now);
                    self.wave_elapsed = Some(0.0);
                    self.play_sound(SoundCue::Success);
                }
                match error {
                    _ if needs_admin => {
                        self.toast(format!("{applied} of {wanted} on. The rest need administrator rights"));
                        self.offer_admin();
                    }
                    Some(e) => self.fail(format!("{applied} of {wanted} on. {e}")),
                    None if restart => self.toast(format!("{applied} of {wanted} optimizations on. Restart Windows to finish")),
                    None => self.toast(format!("{applied} of {wanted} optimizations on")),
                }
            }
            Event::Startup(entries) => {
                self.live.startup = entries;
                self.bump_debloat_body();
            }
            Event::StartupIcon { id, width, height, rgba } => {
                self.debloat_icons.insert(id, rune::Pixels::from_rgba(width, height, rgba));
                self.bump_debloat_body();
            }
            Event::StartupChanged { id, enabled, error } => {
                if let Some(entry) = self.live.startup.iter_mut().find(|e| e.id == id) {
                    entry.enabled = enabled;
                }
                self.resolve_switch_pending(&format!("startup-switch-{id}"), enabled);
                if let Some(e) = error {
                    self.fail(e);
                }
                self.bump_debloat_body();
            }
            Event::Reverted(result) => {
                self.live.busy_reverting = false;
                self.sync_optimize_phase();
                match result {
                    Ok(0) => self.toast("Nothing to revert"),
                    Ok(n) => {
                        self.play_sound(SoundCue::Success);
                        self.toast(format!("Undid {n} changes. Restart Windows to finish"));
                    }
                    Err(e) => self.fail(e),
                }
            }
            Event::Relaunched(Ok(())) => tx.close_window(),
            Event::Relaunched(Err(e)) => self.fail(e),
        }
    }

    /// Shows a card's real state, unless a newer click on it is still queued.
    fn show_tweak(&mut self, id: &'static str, on: bool) {
        let was = self.general_enabled.contains(id);
        if was == on || self.live.tweaks_pending.get(id).is_some_and(|n| *n > 0) {
            return;
        }
        self.begin_switch_anim(&format!("{id}-switch"), was);
        if on {
            self.general_enabled.insert(id);
        } else {
            self.general_enabled.remove(id);
            if let Some(waves) = self.general_sweeps.get_mut(id) {
                dissolve_featured_sweeps(waves);
            }
        }
    }

    fn tweak_answer(&mut self, id: &'static str, on: bool, already_set: bool, error: Option<String>, now: f64) {
        settle(self.live.tweaks_pending.entry(id).or_default());
        let was = self.general_enabled.contains(id);
        if on {
            self.general_enabled.insert(id);
        } else {
            self.general_enabled.remove(id);
            if let Some(waves) = self.general_sweeps.get_mut(id) {
                dissolve_featured_sweeps(waves);
            }
        }
        // Optimize turned it on: light the card up the way a click on its switch does.
        if !was && self.general_enabled.contains(id) && GENERAL_TWEAKS.iter().any(|t| t.id == id && t.accent.is_some()) {
            push_featured_sweep(self.general_sweeps.entry(id).or_default());
        }
        if already_set {
            self.live.already_set.insert(id);
        } else {
            self.live.already_set.remove(id);
        }
        self.sync_optimize_phase();
        if id == "nvidia-profile" && self.nvidia_apply_phase == MorphPhase::Loading {
            if error.is_none() {
                self.nvidia_apply_phase = MorphPhase::Success;
                // Joins the simulated flow where it returns the button to idle.
                self.nvidia_apply_started_at = Some(now - 0.65);
                self.play_sound(SoundCue::Success);
            } else {
                self.nvidia_apply_phase = MorphPhase::Idle;
            }
        }
        self.resolve_switch_pending(&format!("{id}-switch"), on);
        match error {
            Some(e) => self.fail(e),
            // Optimize says it once, at the end.
            None if self.optimize_phase != MorphPhase::Loading && GENERAL_TWEAKS.iter().any(|t| t.id == id && t.needs_reboot) => {
                self.toast("Restart Windows to finish this change");
            }
            None => {}
        }
        self.bump_general_body();
    }

    pub fn show_defender(&mut self, disabled: bool) {
        self.defender_disabled = disabled;
        if disabled {
            push_featured_sweep(&mut self.defender_sweeps);
        } else {
            dissolve_featured_sweeps(&mut self.defender_sweeps);
        }
    }
}
