//! The one worker thread that changes Windows. It owns the rollback journal, runs jobs strictly
//! in order, and answers with events that `state::poll` applies to the UI.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use crate::data::general_tweaks::GENERAL_TWEAKS;
use crate::sys::admin;
use crate::sys::backup::{BackupJournal, UserSettings, revert_all_tweaks};
use crate::sys::cleanup_win;
pub use crate::sys::messages::{Event, GeneralState, Job, ServicesState, UnitNote};
use crate::sys::messages::{OPTIMIZE_SERVICES, optimize_preset};
use crate::sys::services_win::{self, ServiceError};
use crate::sys::startup_win;
use crate::sys::{live, network_win, tweaks_win};

/// Relaunched apps lose Efficiency Mode, so it is re-applied this often while it is on.
const ECOQOS_RESCAN: Duration = Duration::from_secs(30);

/// Pause between two cards Optimize turns on, so their switches flip one by one on screen.
const OPTIMIZE_STEP: Duration = Duration::from_millis(if cfg!(test) { 0 } else { 90 });

pub struct Engine {
    jobs: Sender<Job>,
    pub events: Receiver<Event>,
}

impl Engine {
    pub fn start(settings: UserSettings) -> Self {
        let (jobs, job_rx) = channel();
        let (event_tx, events) = channel();
        std::thread::spawn(move || Worker::new(settings, event_tx).run(&job_rx));
        Self { jobs, events }
    }

    /// An engine whose jobs and events the test handles itself. Nothing touches Windows.
    #[cfg(test)]
    pub fn detached() -> (Self, Receiver<Job>, Sender<Event>) {
        let (jobs, job_rx) = channel();
        let (event_tx, events) = channel();
        (Self { jobs, events }, job_rx, event_tx)
    }

    pub fn send(&self, job: Job) {
        let _ = self.jobs.send(job);
    }
}

struct Worker {
    journal: BackupJournal,
    settings: UserSettings,
    events: Sender<Event>,
    admin: bool,
    foreign_hkcu: bool,
    /// Units whose permissions refused a change; not tried again this session.
    protected: BTreeSet<&'static str>,
}

impl Worker {
    fn new(settings: UserSettings, events: Sender<Event>) -> Self {
        Self {
            journal: BackupJournal::load(),
            settings,
            events,
            admin: admin::is_elevated(),
            foreign_hkcu: admin::hkcu_belongs_to_another_user(),
            protected: BTreeSet::new(),
        }
    }

    fn emit(&self, event: Event) {
        let _ = self.events.send(event);
        crate::sys::wake_ui();
    }

    fn run(mut self, jobs: &Receiver<Job>) {
        self.emit(Event::Admin(self.admin));
        self.report_everything();
        self.report_storage();
        self.report_startup_icons();
        loop {
            if self.settings.ecoqos_enabled {
                tweaks_win::apply_ecoqos(&self.settings.ecoqos_targets, true);
            }
            let job = if self.settings.ecoqos_enabled {
                jobs.recv_timeout(ECOQOS_RESCAN)
            } else {
                jobs.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match job {
                Ok(job) => self.handle(job),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn handle(&mut self, job: Job) {
        match job {
            Job::SetTweak { id, on } => {
                let error = self.set_tweak(id, on).err();
                self.report_tweak(id, on, error);
            }
            Job::SetServices(changes) => self.set_services(&changes),
            Job::ResetServices => self.reset_services(),
            Job::SetDefender(disable) => self.set_defender(disable),
            Job::Cleanup { shader_caches } => {
                let freed_bytes = cleanup_win::run_disk_cleanup(shader_caches, true);
                self.report_storage();
                self.emit(Event::CleanupDone { freed_bytes });
            }
            Job::SetDns(dns) => {
                let error = self
                    .require_admin("Changing DNS")
                    .and_then(|()| network_win::apply_dns_preset(dns, &mut self.journal))
                    .err();
                let active = if live() || error.is_some() { network_win::current_dns() } else { Some(dns) };
                self.emit(Event::Dns { active, error });
            }
            Job::NetOptimize => {
                let error = self
                    .require_admin("Optimizing the network")
                    .and_then(|()| network_win::apply_network_optimizations(&mut self.journal))
                    .err();
                self.emit(Event::NetDone { reset: false, error });
            }
            Job::NetReset => {
                let error = self
                    .require_admin("Resetting the network")
                    .and_then(|()| network_win::reset_network(&mut self.journal))
                    .err();
                self.emit(Event::Dns { active: network_win::current_dns(), error: None });
                self.emit(Event::NetOptimized { on: network_win::network_optimized() });
                self.emit(Event::NetDone { reset: true, error });
            }
            Job::HomeOptimize => self.home_optimize(),
            Job::RelaunchAsAdmin => self.emit(Event::Relaunched(admin::relaunch_as_admin())),
            Job::RevertAll => {
                let result = if self.journal.is_empty() && !self.settings.ecoqos_enabled {
                    Ok(0)
                } else {
                    self.revert_all()
                };
                self.report_everything();
                self.emit(Event::Reverted(result));
            }
            Job::SetStartup { entry, enabled } => {
                let allowed = if entry.machine {
                    self.require_admin("Changing this startup app")
                } else {
                    self.require_own_hkcu()
                };
                let error = allowed
                    .and_then(|()| startup_win::set_startup_enabled(&entry, enabled, &mut self.journal))
                    .err();
                let enabled = if error.is_some() { entry.enabled } else { enabled };
                self.emit(Event::StartupChanged { id: entry.id, enabled, error });
            }
            Job::SaveSettings(settings) => {
                // Whether EcoQoS is on belongs to this thread; the UI only edits the rest.
                self.settings = UserSettings { ecoqos_enabled: self.settings.ecoqos_enabled, ..settings };
                let _ = self.settings.save();
            }
        }
    }

    fn report_everything(&self) {
        self.report_services();
        self.report_defender();
        self.report_general();
        self.emit(Event::Dns { active: network_win::current_dns(), error: None });
        self.emit(Event::NetOptimized { on: network_win::network_optimized() });
        self.emit(Event::Startup(startup_win::list_startup_entries()));
    }

    fn report_startup_icons(&self) {
        for entry in startup_win::list_startup_entries() {
            let icon = entry.icon_source.as_deref().and_then(crate::sys::debloat_win::cached_icon_rgba);
            if let Some((width, height, rgba)) = icon {
                self.emit(Event::StartupIcon { id: entry.id, width, height, rgba });
            }
        }
    }

    fn require_admin(&self, what: &str) -> Result<(), String> {
        // A dry run changes nothing, so it can be clicked through without elevation.
        if self.admin || !live() { Ok(()) } else { Err(format!("{what} needs administrator rights")) }
    }

    fn require_own_hkcu(&self) -> Result<(), String> {
        if self.foreign_hkcu {
            Err("Tear is running as another user, so this would change the wrong account".into())
        } else {
            Ok(())
        }
    }

    fn revert_all(&mut self) -> Result<usize, String> {
        self.require_admin("Reverting everything")?;
        let mut undone = 0;
        if self.settings.ecoqos_enabled {
            tweaks_win::apply_ecoqos(&self.settings.ecoqos_targets, false);
            self.settings.ecoqos_enabled = false;
            self.settings.save()?;
            undone += 1;
        }
        revert_all_tweaks(&mut self.journal).map(|n| n + undone)
    }

    fn set_tweak(&mut self, id: &'static str, on: bool) -> Result<(), String> {
        if let Some((_, why)) = tweaks_win::blocked_tweaks().into_iter().find(|(blocked, _)| *blocked == id) {
            return Err(why.into());
        }
        if tweaks_win::needs_admin(id) {
            self.require_admin("This tweak")?;
        }
        if tweaks_win::writes_hkcu(id) {
            self.require_own_hkcu()?;
        }
        if !on {
            return tweaks_win::turn_off_general_tweak(id, &mut self.journal, &mut self.settings);
        }
        let result = tweaks_win::apply_general_tweak(id, true, &mut self.journal, &mut self.settings);
        // Half a tweak is worse than none: put back whatever it managed to change.
        if result.is_err() {
            let _ = tweaks_win::apply_general_tweak(id, false, &mut self.journal, &mut self.settings);
        }
        result
    }

    fn report_tweak(&self, id: &'static str, wanted: bool, error: Option<String>) {
        let on = if live() || error.is_some() {
            tweaks_win::detect_general_tweak_state(id, &self.settings)
        } else {
            wanted
        };
        let already_set = on && !tweaks_win::changed_by_tear(id, &self.journal) && live();
        self.emit(Event::Tweak { id, on, already_set, error });
    }

    fn report_general(&self) {
        let mut state = GeneralState { laptop: tweaks_win::is_laptop(), ..GeneralState::default() };
        for tweak in GENERAL_TWEAKS {
            if tweaks_win::needs_admin(tweak.id) && !self.admin {
                state.needs_admin.insert(tweak.id);
            }
            if tweaks_win::detect_general_tweak_state(tweak.id, &self.settings) {
                state.on.insert(tweak.id);
                if !tweaks_win::changed_by_tear(tweak.id, &self.journal) {
                    state.already_set.insert(tweak.id);
                }
            }
            if self.foreign_hkcu && tweaks_win::writes_hkcu(tweak.id) {
                state.blocked.insert(tweak.id, "Tear is running as another user, so this would change the wrong account.");
            }
        }
        state.blocked.extend(tweaks_win::blocked_tweaks());
        state.notes.extend(tweaks_win::tweak_notes(services_win::tamper_protection_on()));
        self.emit(Event::General(state));
    }

    fn report_services(&self) {
        self.emit(Event::Services { state: Some(self.services_state()), answered: false, error: None });
    }

    /// Replies to a services job.
    fn answer_services(&self, error: Option<String>) {
        let state = (live() || error.is_some()).then(|| self.services_state());
        self.emit(Event::Services { state, answered: true, error });
    }

    fn services_state(&self) -> ServicesState {
        let mut disabled = BTreeSet::new();
        let mut notes = BTreeMap::new();
        let states = services_win::query_all_service_states();
        for unit in services_win::units() {
            match states.get(unit.id) {
                Some(Ok(4)) => {
                    disabled.insert(unit.id);
                }
                Some(Ok(_)) if self.journal.service_originals.contains_key(unit.service_name) => {
                    notes.insert(unit.id, UnitNote::Reenabled);
                }
                Some(Err(ServiceError::Missing)) => {
                    notes.insert(unit.id, UnitNote::Missing);
                }
                _ => {}
            }
            if self.protected.contains(unit.id) {
                notes.insert(unit.id, UnitNote::Protected);
            }
        }
        ServicesState { disabled, notes, changed_by_tear: !self.journal.service_originals.is_empty() }
    }

    fn set_services(&mut self, changes: &[(&'static str, bool)]) {
        if let Err(e) = self.require_admin("Changing services") {
            return self.answer_services(Some(e));
        }
        let mut error = None;
        for (id, disable) in changes {
            let Some(unit) = services_win::units().find(|u| u.id == *id) else { continue };
            if self.protected.contains(id) {
                continue;
            }
            if let Err(e) = services_win::set_service_disabled(unit.service_name, *disable, &mut self.journal) {
                if e == ServiceError::Protected.message(unit.service_name) {
                    self.protected.insert(unit.id);
                }
                error = error.or(Some(e));
            }
        }
        self.answer_services(error);
    }

    fn reset_services(&mut self) {
        let mut error = self.require_admin("Resetting services").err();
        if error.is_none() {
            let names: Vec<String> = self.journal.service_originals.keys().cloned().collect();
            for name in names {
                if let Err(e) = services_win::restore_service(&name, &mut self.journal) {
                    error = error.or(Some(e));
                }
            }
            if services_win::defender_disabled()
                && let Err(e) = services_win::set_defender_disabled(false, &mut self.journal)
            {
                error = error.or(Some(e));
            }
        }
        self.emit(Event::Services { state: Some(self.services_state()), answered: true, error });
        self.report_defender();
    }

    fn report_defender(&self) {
        let disabled = Some(services_win::defender_disabled());
        self.emit(Event::Defender { disabled, blocked: false, answered: false, error: None });
    }

    /// Replies to a Defender job. `blocked` means Tamper Protection is on.
    fn answer_defender(&self, blocked: bool, error: Option<String>) {
        let disabled = (live() || blocked || error.is_some()).then(services_win::defender_disabled);
        self.emit(Event::Defender { disabled, blocked, answered: true, error });
    }

    fn set_defender(&mut self, disable: bool) {
        if let Err(e) = self.require_admin("Changing Defender") {
            return self.answer_defender(false, Some(e));
        }
        if disable && services_win::tamper_protection_on() {
            return self.answer_defender(true, None);
        }
        let error = services_win::set_defender_disabled(disable, &mut self.journal).err();
        self.answer_defender(false, error);
    }

    fn report_storage(&self) {
        if let Some(info) = cleanup_win::scan_storage_breakdown() {
            self.emit(Event::Storage(info));
        }
    }

    fn home_optimize(&mut self) {
        // Best effort: System Restore may be off, and every change is journaled anyway.
        let point = if self.admin { admin::create_restore_point("Tear: before Optimize").ok() } else { None };
        let ids: Vec<&'static str> = optimize_preset(tweaks_win::is_laptop()).collect();
        let mut done = self.turn_on(&ids);
        let more = self.optimize_services().and(self.optimize_network());
        if let (Event::OptimizeDone { error, .. }, Err(e)) = (&mut done, more) {
            error.get_or_insert(e);
        }
        // The Recycle Bin holds the user's own files, so one click on "Run" leaves it alone.
        cleanup_win::run_disk_cleanup(false, false);
        self.report_storage();
        if let Some(point) = point {
            admin::end_restore_point(point);
        }
        self.emit(done);
    }

    /// Without administrator rights the cards already report that, so these two just do nothing.
    fn optimize_services(&mut self) -> Result<(), String> {
        if self.require_admin("").is_err() {
            return Ok(());
        }
        let mut result = Ok(());
        let states = services_win::query_all_service_states();
        for unit in services_win::units().filter(|u| OPTIMIZE_SERVICES.contains(&u.id)) {
            // Missing or already disabled (4) is as good as done.
            if !matches!(states.get(unit.id), Some(Ok(start)) if *start != 4) {
                continue;
            }
            result = result.and(services_win::set_service_disabled(unit.service_name, true, &mut self.journal));
        }
        self.report_services();
        result
    }

    fn optimize_network(&mut self) -> Result<(), String> {
        if self.require_admin("").is_err() {
            return Ok(());
        }
        let result = network_win::apply_network_optimizations(&mut self.journal);
        self.emit(Event::NetOptimized { on: network_win::network_optimized() || (!live() && result.is_ok()) });
        result
    }

    /// Turns cards on one by one and returns the summary, which is the only place errors go.
    fn turn_on(&mut self, ids: &[&'static str]) -> Event {
        let mut applied = 0;
        let mut needs_admin = false;
        let mut restart = false;
        let mut error = None;
        let blocked = tweaks_win::blocked_tweaks();
        let preset = ids.iter().copied().filter(|id| !blocked.iter().any(|(b, _)| b == id));
        let wanted = preset.clone().count();
        for id in preset {
            if tweaks_win::detect_general_tweak_state(id, &self.settings) {
                applied += 1;
                continue;
            }
            if tweaks_win::needs_admin(id) && self.require_admin("").is_err() {
                needs_admin = true;
                continue;
            }
            let result = self.set_tweak(id, true);
            applied += usize::from(result.is_ok());
            restart |= result.is_ok() && GENERAL_TWEAKS.iter().any(|t| t.id == id && t.needs_reboot);
            self.report_tweak(id, result.is_ok(), None);
            error = error.or(result.err());
            std::thread::sleep(OPTIMIZE_STEP);
        }
        Event::OptimizeDone { applied, wanted, needs_admin, restart, error }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worker() -> (Worker, Receiver<Event>) {
        let (event_tx, events) = channel();
        let worker = Worker {
            journal: BackupJournal::default(),
            settings: UserSettings::default(),
            events: event_tx,
            admin: false,
            foreign_hkcu: false,
            protected: BTreeSet::new(),
        };
        (worker, events)
    }

    /// The whole of Optimize against this PC, where tests may read everything but change nothing.
    #[test]
    fn optimize_goes_through_without_errors() {
        assert!(!live());
        let (mut worker, _events) = worker();
        let ids: Vec<&'static str> = optimize_preset(false).collect();
        let Event::OptimizeDone { applied, wanted, needs_admin, error, .. } = worker.turn_on(&ids) else {
            panic!("no summary")
        };
        println!("optimize_goes_through_without_errors {applied} of {wanted}");
        assert_eq!((applied, needs_admin, error), (wanted, false, None));
        assert!(wanted + 5 > ids.len(), "only a few cards may be blocked on one PC");
        assert_eq!(worker.optimize_services(), Ok(()));
        // Every other card that needs no particular hardware goes on and off again.
        for t in GENERAL_TWEAKS.iter().filter(|t| !["nvidia-profile", "nic-interrupts"].contains(&t.id)) {
            for on in [true, false] {
                let result = tweaks_win::apply_general_tweak(t.id, on, &mut worker.journal, &mut worker.settings);
                assert!(result.is_ok() || t.id == "winsat-benchmark", "{} {on}: {result:?}", t.id);
            }
        }
        assert!(worker.journal.registry_originals.is_empty(), "{:?}", worker.journal.registry_originals.keys());
        // Turning off what another tool turned on. The cards already on here take the longer way.
        for t in GENERAL_TWEAKS.iter().filter(|t| t.id != "nvidia-profile") {
            let result = tweaks_win::turn_off_general_tweak(t.id, &mut worker.journal, &mut worker.settings);
            let refused = ["ssd-trim", "msi-mode", "memory-integrity"].contains(&t.id);
            assert!(result.is_ok() || refused, "{}: {result:?}", t.id);
        }
        println!("optimize_goes_through_without_errors {} values to reset", worker.journal.registry_originals.len());
    }

    /// Runs the real loop with cards that cannot be applied on any PC.
    #[test]
    fn home_optimize_reports_failures_once() {
        let (mut worker, events) = worker();
        let Event::OptimizeDone { applied, wanted, error, .. } = worker.turn_on(&["no-such-card", "nor-this-one"]) else {
            panic!("no summary")
        };
        let mut refused = 0;
        for event in events.try_iter() {
            let Event::Tweak { id, on, error, .. } = event else { panic!("only cards report here") };
            assert!(!on && error.is_none(), "{id} must stay off and leave the error to the summary");
            refused += 1;
        }
        println!("home_optimize_reports_failures_once refused={refused} of {wanted}, summary error {error:?}");
        assert_eq!((applied, refused, wanted), (0, 2, 2));
        assert!(error.is_some());
    }
}
