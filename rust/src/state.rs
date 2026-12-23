//! Unified Tear application state and frame-clock `poll` driver.

use std::collections::{BTreeMap, BTreeSet};

use rune::{Color, TextEdit, Tx};

use crate::data::debloat_apps::{
    AppCategory, DebloatSortOption, InstalledApp, mock_installed_apps,
};
use crate::data::general_tweaks::GeneralSortOption;
use crate::data::network_test::{
    DnsPresetId, NetworkTestSnapshot, TEST_DURATION_SECS, TestPhase, TestRunProfile,
    build_test_run_profile, dns_preset, snapshot_for_progress,
};
use crate::data::services::{
    SERVICE_CATEGORIES, ServiceCategory, ServiceCategoryId, ServiceSubgroup, ServicesFilterOption,
    SubgroupState, WindowsServiceUnit, initial_disabled_units, subgroup_state,
};
use crate::data::telemetry::{
    STEP_DURATION_SECS, SimpleRng, TOTAL_DISK_GB, StorageSegment, TelemetrySnapshot, TempUnit,
    create_initial_telemetry, ease_out_cubic, initial_disk_segments, step_telemetry,
};
use crate::sys::audio::SoundCue;
use crate::ui::MorphPhase;

/// Height-reveal driver for the unified dropdown containers.
#[derive(Clone, Copy, Debug, Default)]
pub struct MenuReveal {
    pub t: f32,
    pub v: f32,
    pub active: bool,
    /// Drop-shadow strength. Stays 0 while the box moves and fades to 1 once it has settled open.
    pub shadow: f32,
}

/// The four toolbar/action-bar dropdowns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    GeneralSort,
    DebloatSort,
    NetDns,
    ServicesFilter,
}

impl Menu {
    pub const ALL: [Self; 4] = [Self::GeneralSort, Self::DebloatSort, Self::NetDns, Self::ServicesFilter];
}

/// Hover glows that belong to window chrome, toolbars and dropdowns, not to a view body.
fn is_chrome_hover(key: &str) -> bool {
    // The app list is tracked like every card but draws no glow, so it must not rebuild 75 rows
    // on every pointer move.
    key == "debloat-table"
        || key.starts_with("nav-")
        || key.starts_with("caption-")
        || key.starts_with("footer-")
        || key.ends_with("-box")
        || key.ends_with("-closed")
        || key.ends_with("-search")
        || matches!(key, "services-reset-button" | "debloat-refresh-button")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavSection {
    Home,
    General,
    Debloating,
    Networking,
    Services,
}

impl NavSection {
    pub const ALL: [Self; 5] = [
        Self::Home,
        Self::General,
        Self::Debloating,
        Self::Networking,
        Self::Services,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::General => "general",
            Self::Debloating => "debloating",
            Self::Networking => "networking",
            Self::Services => "services",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::General => "General",
            Self::Debloating => "Debloating",
            Self::Networking => "Networking",
            Self::Services => "Services",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Home => 0,
            Self::General => 1,
            Self::Debloating => 2,
            Self::Networking => 3,
            Self::Services => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempLane {
    Cpu,
    Gpu,
}

pub struct TearState {
    pub now: f64,
    pub active_section: NavSection,
    pub sidebar_tap_started_at: Option<f64>,
    pub sidebar_travel_started_at: Option<f64>,
    pub sidebar_travel_prev_index: usize,
    pub hovered_nav: Option<NavSection>,
    pub hovered_caption: Option<u8>,

    // Home live telemetry
    pub rng: SimpleRng,
    pub telemetry_prev: TelemetrySnapshot,
    pub telemetry_curr: TelemetrySnapshot,
    pub telemetry_tick: u64,
    pub telemetry_cycle_start: f64,
    pub telemetry_progress: f32,
    pub telemetry_rx: Option<std::sync::mpsc::Receiver<crate::data::telemetry::LiveTelemetrySample>>,
    pub telemetry_live: bool,
    pub telemetry_live_seeded: bool,
    /// Read by the telemetry thread, which only samples while Home is on screen.
    pub home_active: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub temp_unit: TempUnit,
    pub hovered_temp_lane: Option<TempLane>,

    // Home Optimize + full-window dither wave
    pub optimize_phase: MorphPhase,
    pub optimize_started_at: Option<f64>,
    pub optimize_charge: f32,
    pub optimize_sweep_env: f32,
    pub optimize_sweep_pos: f32,
    pub wave_started_at: Option<f64>,
    pub wave_elapsed: Option<f32>,

    // Home Disk cleanup + smooth 520ms used-GB count-down
    pub disk_segments: Vec<StorageSegment>,
    pub disk_total_gb: f32,
    pub disk_displayed_used_gb: f32,
    pub disk_anim_from_gb: f32,
    pub disk_anim_to_gb: f32,
    pub disk_anim_started_at: Option<f64>,
    pub hovered_disk_segment: Option<&'static str>,
    pub disk_clean_phase: MorphPhase,
    pub disk_clean_started_at: Option<f64>,

    // Per-segment smooth 500ms ease-out displayed-GB glide (PROMPT §5)
    pub disk_displayed_gb: Vec<f32>,
    pub disk_seg_from_gb: Vec<f32>,
    pub disk_seg_to_gb: Vec<f32>,
    pub disk_seg_anim_started_at: Option<f64>,
    // Per-segment hover dim glide opacity 1.0 <-> 0.30 (500ms ease-out)
    pub disk_seg_dim: Vec<f32>,
    pub disk_seg_dim_from: Vec<f32>,
    pub disk_seg_dim_targets: Vec<f32>,
    pub disk_seg_dim_started_at: Option<f64>,

    // General tweaks
    pub general_query: TextEdit,
    pub general_sort: GeneralSortOption,
    pub general_sort_open: bool,
    pub general_sort_reveal: MenuReveal,
    pub general_sort_anchor: [f32; 4],
    pub general_enabled: BTreeSet<&'static str>,
    pub general_sweeps: BTreeMap<&'static str, Vec<FeaturedSweep>>,
    pub nvidia_apply_phase: MorphPhase,
    pub nvidia_apply_started_at: Option<f64>,
    /// Version of the memoized General body; `general_body_dirty` is applied to it as soon as
    /// the sort dropdown stops moving.
    pub general_body_gen: u64,
    pub general_body_dirty: bool,

    // Debloating
    pub debloat_query: TextEdit,
    pub debloat_sort: DebloatSortOption,
    pub debloat_sort_open: bool,
    pub debloat_sort_reveal: MenuReveal,
    pub debloat_sort_anchor: [f32; 4],
    pub debloat_category: AppCategory,
    pub debloat_apps: Vec<InstalledApp>,
    pub debloat_selected: BTreeSet<String>,
    pub debloat_icons: BTreeMap<String, rune::Pixels>,
    pub debloat_loading: bool,
    pub debloat_using_real_pc: bool,
    #[cfg(windows)]
    pub debloat_scan_rx: Option<std::sync::mpsc::Receiver<crate::sys::debloat_win::ScanEvent>>,
    pub debloat_uninstall_rx: Option<std::sync::mpsc::Receiver<Vec<String>>>,
    pub debloat_body_gen: u64,
    pub debloat_refresh_started_at: Option<f64>,
    pub debloat_auto_phase: MorphPhase,
    pub debloat_auto_started_at: Option<f64>,
    pub debloat_auto_success_label: String,
    pub debloat_uninstall_phase: MorphPhase,
    pub debloat_uninstall_started_at: Option<f64>,

    // Networking
    pub net_snapshot: NetworkTestSnapshot,
    pub net_profile: Option<TestRunProfile>,
    pub net_test_started_at: Option<f64>,
    pub net_run_counter: u32,
    pub net_optimized: bool,
    pub net_optimize_phase: MorphPhase,
    pub net_optimize_started_at: Option<f64>,
    pub net_reset_phase: MorphPhase,
    pub net_reset_started_at: Option<f64>,
    pub net_dns: DnsPresetId,
    pub net_live_rx: Option<std::sync::mpsc::Receiver<crate::data::network_test::NetworkTestSnapshot>>,
    pub net_live_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub net_dns_open: bool,
    pub net_dns_reveal: MenuReveal,
    pub net_dns_anchor: [f32; 4],
    pub net_show_details: bool,
    pub net_displayed_share: f32,
    pub net_displayed_bar_pcts: [f32; 3],

    // Services
    pub services_query: TextEdit,
    pub services_filter: ServicesFilterOption,
    pub services_filter_open: bool,
    pub services_filter_reveal: MenuReveal,
    pub services_filter_anchor: [f32; 4],
    pub defender_disabled: bool,
    pub defender_sweeps: Vec<FeaturedSweep>,
    pub disabled_units: BTreeSet<&'static str>,
    pub expanded_subgroups: BTreeSet<&'static str>,
    pub subgroup_reveals: BTreeMap<&'static str, MenuReveal>,
    /// Version of the memoized Services body (see `general_body_gen`).
    pub services_body_gen: u64,
    pub services_body_dirty: bool,

    // Item6 toggle animations: continuous featured-card dither charge + switch flights
    pub featured_charges: BTreeMap<&'static str, f32>,
    pub defender_charge: f32,
    pub switch_anims: BTreeMap<String, SwitchAnim>,

    // STEP4 Apple Liquid Glass cursor-tracking hover state per card/control key
    pub glass_hovers: BTreeMap<String, GlassHover>,
    pub glass_rects: BTreeMap<String, [f32; 4]>,
    pub general_icon_glows: BTreeMap<&'static str, f32>,
    pub service_cat_glows: BTreeMap<&'static str, f32>,
    pub defender_icon_glow: f32,
    pub service_badge_anims: BTreeMap<&'static str, StatusBadgeAnim>,
    pub button_morphs: BTreeMap<String, ButtonMorphAnim>,

    /// The worker that changes Windows, and what it reported. Idle in tests and previews.
    pub live: crate::live::Live,
}

#[derive(Clone, Debug)]
pub struct ButtonMorphAnim {
    pub shown_label: String,
    pub shown_secondary: Option<String>,
    pub shown_phase: MorphPhase,
    pub target_label: String,
    pub target_secondary: Option<String>,
    pub target_phase: MorphPhase,
    pub swap_stage: u8,
    pub swap_t: f32,
    pub cur_w: f32,
    pub target_w: f32,
    pub w_vel: f32,
    pub ambient_alpha: f32,
}

#[derive(Clone, Debug)]
pub struct StatusBadgeAnim {
    pub t: f32,
    pub last_text: String,
    pub last_is_danger: bool,
    pub last_is_partial: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct GlassHover {
    pub hovered: bool,
    pub target_x: f32,
    pub target_y: f32,
    pub cur_x: f32,
    pub cur_y: f32,
    pub intensity: f32,
}

impl Default for TearState {
    fn default() -> Self {
        let mut rng = SimpleRng::new(0x5445_4152);
        let initial = create_initial_telemetry();
        let next = step_telemetry(&initial, 1, &mut rng);

        let initial_disk = initial_disk_segments();
        let initial_used_gb: f32 = initial_disk.iter().map(|seg| seg.gb).sum();
        let seg_gbs: Vec<f32> = initial_disk.iter().map(|seg| seg.gb).collect();

        let mut default_state = Self {
            now: 0.0,
            active_section: NavSection::Home,
            sidebar_tap_started_at: None,
            sidebar_travel_started_at: None,
            sidebar_travel_prev_index: 0,
            hovered_nav: None,
            hovered_caption: None,

            rng,
            telemetry_prev: initial,
            telemetry_curr: next,
            telemetry_tick: 0,
            telemetry_cycle_start: 0.0,
            telemetry_progress: 0.0,
            telemetry_rx: None,
            telemetry_live: false,
            telemetry_live_seeded: false,
            home_active: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
            temp_unit: TempUnit::C,
            hovered_temp_lane: None,

            optimize_phase: MorphPhase::Idle,
            optimize_started_at: None,
            optimize_charge: 0.0,
            optimize_sweep_env: 0.0,
            optimize_sweep_pos: -0.25,
            wave_started_at: None,
            wave_elapsed: None,

            disk_segments: initial_disk,
            disk_total_gb: TOTAL_DISK_GB,
            disk_displayed_used_gb: initial_used_gb,
            disk_anim_from_gb: initial_used_gb,
            disk_anim_to_gb: initial_used_gb,
            disk_anim_started_at: None,
            hovered_disk_segment: None,
            disk_clean_phase: MorphPhase::Idle,
            disk_clean_started_at: None,
            disk_displayed_gb: seg_gbs.clone(),
            disk_seg_from_gb: seg_gbs.clone(),
            disk_seg_to_gb: seg_gbs.clone(),
            disk_seg_anim_started_at: None,
            disk_seg_dim: vec![1.0; seg_gbs.len()],
            disk_seg_dim_from: vec![1.0; seg_gbs.len()],
            disk_seg_dim_targets: vec![1.0; seg_gbs.len()],
            disk_seg_dim_started_at: None,

            general_query: TextEdit::new(""),
            general_sort: GeneralSortOption::Default,
            general_sort_open: false,
            general_sort_reveal: MenuReveal::default(),
            general_sort_anchor: [0.0; 4],
            general_enabled: BTreeSet::new(),
            general_sweeps: BTreeMap::new(),
            nvidia_apply_phase: MorphPhase::Idle,
            nvidia_apply_started_at: None,
            general_body_gen: 1,
            general_body_dirty: false,

            debloat_query: TextEdit::new(""),
            debloat_sort: DebloatSortOption::NameAsc,
            debloat_sort_open: false,
            debloat_sort_reveal: MenuReveal::default(),
            debloat_sort_anchor: [0.0; 4],
            debloat_category: AppCategory::Desktop,
            debloat_apps: mock_installed_apps(),
            debloat_selected: BTreeSet::new(),
            debloat_icons: BTreeMap::new(),
            debloat_loading: false,
            debloat_using_real_pc: false,
            #[cfg(windows)]
            debloat_scan_rx: None,
            debloat_uninstall_rx: None,
            debloat_body_gen: 1,
            debloat_refresh_started_at: None,
            debloat_auto_phase: MorphPhase::Idle,
            debloat_auto_started_at: None,
            debloat_auto_success_label: "Selected".to_string(),
            debloat_uninstall_phase: MorphPhase::Idle,
            debloat_uninstall_started_at: None,

            net_snapshot: NetworkTestSnapshot::default(),
            net_profile: None,
            net_test_started_at: None,
            net_run_counter: 0,
            net_optimized: false,
            net_optimize_phase: MorphPhase::Idle,
            net_optimize_started_at: None,
            net_reset_phase: MorphPhase::Idle,
            net_reset_started_at: None,
            net_dns: DnsPresetId::Cloudflare,
            net_live_rx: None,
            net_live_cancel: None,
            net_dns_open: false,
            net_dns_reveal: MenuReveal::default(),
            net_dns_anchor: [0.0; 4],
            net_show_details: false,
            net_displayed_share: 0.42,
            net_displayed_bar_pcts: [0.08; 3],

            services_query: TextEdit::new(""),
            services_filter: ServicesFilterOption::All,
            services_filter_open: false,
            services_filter_reveal: MenuReveal::default(),
            services_filter_anchor: [0.0; 4],
            defender_disabled: false,
            defender_sweeps: Vec::new(),
            disabled_units: initial_disabled_units(),
            expanded_subgroups: BTreeSet::new(),
            subgroup_reveals: BTreeMap::new(),
            services_body_gen: 1,
            services_body_dirty: false,

            featured_charges: BTreeMap::from([
                ("power-plan", 0.0),
                ("nvidia-profile", 0.0),
            ]),
            defender_charge: 0.0,
            switch_anims: BTreeMap::new(),
            glass_hovers: BTreeMap::new(),
            glass_rects: BTreeMap::new(),
            general_icon_glows: BTreeMap::new(),
            service_cat_glows: BTreeMap::new(),
            defender_icon_glow: 0.0,
            service_badge_anims: BTreeMap::new(),
            button_morphs: BTreeMap::new(),
            live: crate::live::Live::default(),
        };
        default_state.seed_service_badges();
        default_state
    }
}

pub fn estimate_morph_button_width(
    label: &str,
    secondary: Option<&str>,
    has_icon: bool,
    height: f32,
) -> f32 {
    let pad_x = if height >= 30.0 { 12.0 } else { 10.0 };
    let char_w = if height >= 30.0 { 6.7 } else { 6.35 };
    let label_w: f32 = label
        .chars()
        .map(|c| match c {
            'i' | 'l' | 'I' | '1' | '.' | '·' | '!' | '\'' => char_w * 0.52,
            'm' | 'w' | 'M' | 'W' | '…' => char_w * 1.32,
            ' ' => char_w * 0.55,
            'A'..='Z' => char_w * 1.12,
            _ => char_w,
        })
        .sum();
    let icon_w = if has_icon { 12.0 + 6.0 } else { 0.0 };
    let sec_w = match secondary {
        Some(sec) if !sec.is_empty() => 6.0 + (sec.len() as f32) * 6.4,
        _ => 0.0,
    };
    (pad_x * 2.0 + icon_w + label_w + sec_w + 6.0).ceil()
}

fn step_button_morph(
    map: &mut BTreeMap<String, ButtonMorphAnim>,
    key: &str,
    target_label: &str,
    target_secondary: Option<String>,
    target_phase: MorphPhase,
    has_icon: bool,
    height: f32,
    has_ambient: bool,
    dt: f32,
) -> bool {
    let target_w = estimate_morph_button_width(target_label, target_secondary.as_deref(), has_icon, height);
    let target_amb = if has_ambient { 1.0_f32 } else { 0.0_f32 };
    let Some(anim) = map.get_mut(key) else {
        map.insert(
            key.to_string(),
            ButtonMorphAnim {
                shown_label: target_label.to_string(),
                shown_secondary: target_secondary.clone(),
                shown_phase: target_phase,
                target_label: target_label.to_string(),
                target_secondary,
                target_phase,
                swap_stage: 0,
                swap_t: 1.0,
                cur_w: target_w,
                target_w,
                w_vel: 0.0,
                ambient_alpha: target_amb,
            },
        );
        return false;
    };

    let mut moved = false;
    if anim.target_label != target_label
        || anim.target_secondary != target_secondary
        || anim.target_phase != target_phase
    {
        anim.target_label = target_label.to_string();
        anim.target_secondary = target_secondary;
        anim.target_phase = target_phase;
        anim.target_w = target_w;
        if anim.swap_stage == 0 {
            anim.swap_stage = 1;
            anim.swap_t = 0.0;
        } else if anim.swap_stage == 2 {
            anim.swap_stage = 1;
            anim.swap_t = 1.0 - anim.swap_t;
        }
        moved = true;
    } else {
        anim.target_w = target_w;
    }

    let dt_s = dt.clamp(1.0 / 500.0, 0.05);
    if (anim.cur_w - anim.target_w).abs() > 0.08 || anim.w_vel.abs() > 0.2 {
        let omega = 19.0_f32;
        let x0 = anim.cur_w - anim.target_w;
        let v0 = anim.w_vel;
        let exp = (-omega * dt_s).exp();
        let x1 = (x0 + (v0 + omega * x0) * dt_s) * exp;
        let v1 = (v0 - omega * (v0 + omega * x0) * dt_s) * exp;
        anim.cur_w = anim.target_w + x1;
        anim.w_vel = v1;
        if (anim.cur_w - anim.target_w).abs() < 0.08 && anim.w_vel.abs() < 0.2 {
            anim.cur_w = anim.target_w;
            anim.w_vel = 0.0;
        }
        moved = true;
    }

    if anim.swap_stage == 1 {
        anim.swap_t = (anim.swap_t + dt_s / 0.11).min(1.0);
        if anim.swap_t >= 1.0 {
            anim.shown_label = anim.target_label.clone();
            anim.shown_secondary = anim.target_secondary.clone();
            anim.shown_phase = anim.target_phase;
            anim.swap_stage = 2;
            anim.swap_t = 0.0;
        }
        moved = true;
    } else if anim.swap_stage == 2 {
        anim.swap_t = (anim.swap_t + dt_s / 0.17).min(1.0);
        if anim.swap_t >= 1.0 {
            anim.swap_stage = 0;
            anim.swap_t = 1.0;
        }
        moved = true;
    }

    let blend_a = 1.0 - (-12.0 * dt_s).exp();
    if (anim.ambient_alpha - target_amb).abs() > 0.002 {
        anim.ambient_alpha += (target_amb - anim.ambient_alpha) * blend_a;
        moved = true;
    } else if anim.ambient_alpha != target_amb {
        anim.ambient_alpha = target_amb;
        moved = true;
    }

    moved
}

impl TearState {
    pub fn set_menu_open(open_flag: &mut bool, rev: &mut MenuReveal, next: bool) {
        if *open_flag == next {
            return;
        }
        *open_flag = next;
        rev.active = true;
    }

    fn menu_slots(&mut self, menu: Menu) -> (&mut bool, &mut MenuReveal) {
        match menu {
            Menu::GeneralSort => (&mut self.general_sort_open, &mut self.general_sort_reveal),
            Menu::DebloatSort => (&mut self.debloat_sort_open, &mut self.debloat_sort_reveal),
            Menu::NetDns => (&mut self.net_dns_open, &mut self.net_dns_reveal),
            Menu::ServicesFilter => (&mut self.services_filter_open, &mut self.services_filter_reveal),
        }
    }

    fn set_menu(&mut self, menu: Menu, next: bool) {
        let (open, reveal) = self.menu_slots(menu);
        if *open == next {
            return;
        }
        Self::set_menu_open(open, reveal, next);
        self.play_sound(if next { SoundCue::DropdownOpen } else { SoundCue::DropdownClose });
        if next {
            self.prune_hovers_for_menu();
        }
    }

    pub fn toggle_menu(&mut self, menu: Menu) {
        let next = !*self.menu_slots(menu).0;
        self.set_menu(menu, next);
    }

    pub fn close_menu(&mut self, menu: Menu) {
        self.set_menu(menu, false);
    }

    /// Drops card hover melt-outs when a dropdown opens, so they don't redraw under its spring.
    fn prune_hovers_for_menu(&mut self) {
        let body_had_hover = self.glass_hovers.keys().any(|k| !is_chrome_hover(k));
        self.glass_hovers
            .retain(|k, _| k.ends_with("-box") || k.ends_with("-closed"));
        // The memoized body still shows those hovers: rebuild it once, before the spring starts.
        if body_had_hover {
            self.bump_active_body();
        }
    }

    pub fn bump_general_body(&mut self) {
        self.general_body_gen = self.general_body_gen.wrapping_add(1);
        self.general_body_dirty = false;
    }

    pub fn bump_services_body(&mut self) {
        self.services_body_gen = self.services_body_gen.wrapping_add(1);
        self.services_body_dirty = false;
    }

    pub fn bump_debloat_body(&mut self) {
        self.debloat_body_gen = self.debloat_body_gen.wrapping_add(1);
    }

    fn bump_active_body(&mut self) {
        match self.active_section {
            NavSection::General => self.bump_general_body(),
            NavSection::Debloating => self.bump_debloat_body(),
            NavSection::Services => self.bump_services_body(),
            NavSection::Home | NavSection::Networking => {}
        }
    }

    pub fn close_popups(&mut self) {
        for menu in Menu::ALL {
            self.close_menu(menu);
        }
    }

    pub fn navigate(&mut self, section: NavSection) {
        self.close_popups();
        self.active_section = section;
        self.home_active
            .store(section == NavSection::Home, std::sync::atomic::Ordering::Relaxed);
        self.glass_hovers.clear();
        // Hover glows were just cleared, so the memoized body of the target may be out of date.
        self.bump_active_body();
    }

    pub fn set_glass_hover(&mut self, key: &str, hovered: bool) {
        if hovered {
            let entry = self.glass_hovers.entry(key.to_string()).or_insert(GlassHover {
                hovered: true,
                target_x: 0.5,
                target_y: 0.5,
                cur_x: 0.5,
                cur_y: 0.5,
                intensity: 0.0,
            });
            entry.hovered = true;
        } else if let Some(entry) = self.glass_hovers.get_mut(key) {
            entry.hovered = false;
        }
    }

    pub fn set_glass_pointer_event(&mut self, key: &str, p: rune::PointerEvent) {
        let rect = self.glass_rects.get(key).copied();
        let (nx, ny) = match rect {
            Some([rx, ry, rw, rh]) if rw > 0.0 && rh > 0.0 => (
                ((p.window_x - rx) / rw).clamp(0.0, 1.0),
                ((p.window_y - ry) / rh).clamp(0.0, 1.0),
            ),
            _ => (
                (p.x / p.w.max(1.0)).clamp(0.0, 1.0),
                (p.y / p.h.max(1.0)).clamp(0.0, 1.0),
            ),
        };
        if !self.glass_hovers.contains_key(key) {
            self.glass_hovers.insert(
                key.to_string(),
                GlassHover {
                    hovered: true,
                    target_x: nx,
                    target_y: ny,
                    cur_x: nx,
                    cur_y: ny,
                    intensity: 0.0,
                },
            );
            return;
        }
        let Some(entry) = self.glass_hovers.get_mut(key) else { return };
        entry.target_x = nx;
        entry.target_y = ny;
        if entry.intensity < 0.05 {
            entry.cur_x = nx;
            entry.cur_y = ny;
        }
    }

    /// STEP4 Apple Liquid Glass hover rim values for one control: `(cur_x, cur_y, intensity)`
    /// when the glow is mounted (intensity > 0.002), else `None` so idle controls stay clean.
    pub fn glass_hover_state(&self, key: &str) -> Option<(f32, f32, f32, f32, f32)> {
        self.glass_hovers.get(key).and_then(|g| {
            if g.intensity > 0.002 {
                let dx = (g.cur_x - 0.5) * 2.0 * g.intensity;
                let dy = (g.cur_y - 0.5) * 2.0 * g.intensity;
                Some((g.cur_x, g.cur_y, g.intensity, dx, dy))
            } else {
                None
            }
        })
    }

    #[cfg(windows)]
    pub fn start_live_pc_scan(&mut self) {
        let rx = crate::sys::debloat_win::start_pc_app_scan();
        self.debloat_scan_rx = Some(rx);
        self.debloat_using_real_pc = true;
        self.debloat_loading = true;
    }

    #[cfg(windows)]
    pub fn start_live_telemetry(&mut self) {
        let rx = crate::sys::telemetry_win::start_live_telemetry(self.home_active.clone());
        self.telemetry_rx = Some(rx);
        self.telemetry_live = true;
    }

    pub fn seed_service_badges(&mut self) {
        let units = self.disabled_units.clone();
        for category in crate::data::services::SERVICE_CATEGORIES {
            for sub in category.subgroups {
                if sub.unavailable_reason.is_some() || sub.units.is_empty() {
                    continue;
                }
                let (state, dis, tot) = subgroup_state(sub, &units);
                if !matches!(state, crate::data::services::SubgroupState::Disabled | crate::data::services::SubgroupState::Partial) {
                    continue;
                }
                let text = match state {
                    crate::data::services::SubgroupState::Disabled => "Disabled".to_string(),
                    crate::data::services::SubgroupState::Partial => format!("Partial {dis}/{tot}"),
                    _ => continue,
                };
                self.service_badge_anims.insert(
                    sub.id,
                    StatusBadgeAnim {
                        t: 1.0,
                        last_text: text.clone(),
                        last_is_danger: false,
                        last_is_partial: matches!(state, crate::data::services::SubgroupState::Partial),
                    },
                );
            }
        }
    }

    pub fn set_glass_rect(&mut self, key: &str, rect: [f32; 4]) {
        self.glass_rects.insert(key.to_string(), rect);
    }

    pub fn start_sidebar_tap(&mut self) {
        self.sidebar_tap_started_at = Some(-1.0);
        self.sidebar_travel_started_at = None;
    }

    pub fn start_sidebar_travel(&mut self, prev: NavSection) {
        self.sidebar_travel_started_at = Some(-1.0);
        self.sidebar_travel_prev_index = prev.index();
        self.sidebar_tap_started_at = None;
    }

    pub fn start_optimize(&mut self) {
        if self.optimize_phase != MorphPhase::Idle {
            return;
        }
        self.optimize_phase = MorphPhase::Loading;
        self.optimize_started_at = Some(-1.0);
        self.optimize_sweep_pos = -0.25;
        if self.live.engine.is_some() {
            return self.queue_optimize();
        }
        self.wave_started_at = Some(-1.0);
        self.wave_elapsed = Some(0.0);
    }

    pub fn start_disk_cleanup(&mut self) {
        if self.disk_clean_phase != MorphPhase::Idle {
            return;
        }
        self.disk_clean_phase = MorphPhase::Loading;
        if self.live.engine.is_some() {
            return self.queue_cleanup();
        }
        self.disk_clean_started_at = Some(-1.0);
    }

    pub fn toggle_general_tweak(&mut self, id: &'static str, next: bool, has_accent: bool) {
        let switch_key = format!("{id}-switch");
        if self.live.engine.is_some() {
            if self.is_switch_pending(&switch_key) {
                return;
            }
            if !self.queue_tweak(id, next) {
                return;
            }
            self.play_sound(if next { SoundCue::SwitchOn } else { SoundCue::SwitchOff });
            self.begin_switch_pending(&switch_key, !next);
            self.bump_general_body();
            return;
        }
        if !self.queue_tweak(id, next) {
            return;
        }
        self.play_sound(if next { SoundCue::SwitchOn } else { SoundCue::SwitchOff });
        self.begin_switch_anim(&switch_key, !next);
        if next {
            self.general_enabled.insert(id);
            if has_accent {
                push_featured_sweep(self.general_sweeps.entry(id).or_default());
            }
        } else {
            self.general_enabled.remove(id);
            if has_accent && let Some(waves) = self.general_sweeps.get_mut(id) {
                dissolve_featured_sweeps(waves);
            }
        }
        self.sync_optimize_phase();
        self.bump_general_body();
    }

    /// Rendered thumb position of a switch key: the live spring when animating,
    /// otherwise the settled `checked` end.
    pub fn switch_visual_state(&self, key: &str, checked: bool) -> (f32, bool) {
        if let Some(a) = self.switch_anims.get(key) {
            (a.pos.clamp(0.0, 1.0), a.pending)
        } else {
            (if checked { 1.0 } else { 0.0 }, false)
        }
    }

    /// True while the switch is waiting for Windows to confirm its in-flight change.
    pub fn is_switch_pending(&self, key: &str) -> bool {
        self.switch_anims.get(key).is_some_and(|a| a.pending)
    }

    /// Starts (or retargets) a live switch toward the middle pending detent.
    pub fn begin_switch_pending(&mut self, key: &str, currently_checked: bool) {
        let settled = if currently_checked { 1.0 } else { 0.0 };
        let prev = self.switch_anims.get(key).copied();
        self.switch_anims.insert(
            key.to_string(),
            SwitchAnim {
                pos: prev.map_or(settled, |a| a.pos.clamp(0.0, 1.0)),
                vel: prev.map_or(0.0, |a| a.vel),
                target: 0.5,
                pending: true,
                pending_since: -1.0,
                confirmed: None,
            },
        );
    }

    /// Windows (or an error) answered: park the confirmation on the pending entry; `poll`
    /// releases it from `0.5` after `SWITCH_MIN_PENDING_SECS`. Without a pending entry
    /// (background update) glide straight to the confirmed end.
    pub fn resolve_switch_pending(&mut self, key: &str, final_checked: bool) {
        if let Some(a) = self.switch_anims.get_mut(key)
            && a.pending
        {
            a.confirmed = Some(final_checked);
            return;
        }
        self.begin_switch_glide(key, !final_checked, final_checked);
    }

    /// Direct OFF<->ON glide (non-live tests, Optimize preset, Revert All): from the current
    /// rendered `pos` (or `from_checked`) straight to the opposite end, never pending.
    pub fn begin_switch_anim(&mut self, key: &str, from_checked: bool) {
        let settled = if from_checked { 1.0 } else { 0.0 };
        let prev = self.switch_anims.get(key).copied();
        self.switch_anims.insert(
            key.to_string(),
            SwitchAnim {
                pos: prev.map_or(settled, |a| a.pos.clamp(0.0, 1.0)),
                vel: prev.map_or(0.0, |a| a.vel),
                target: if from_checked { 0.0 } else { 1.0 },
                pending: false,
                pending_since: -1.0,
                confirmed: None,
            },
        );
    }

    /// Retarget a switch to `to_checked` without the pending middle stop.
    pub fn glide_switch_to(&mut self, key: &str, from_checked: bool, to_checked: bool) {
        if from_checked == to_checked && !self.is_switch_pending(key) {
            return;
        }
        self.begin_switch_glide(key, from_checked, to_checked);
    }

    /// Glide from `from_checked` toward `to_checked`, starting at the current rendered pos.
    pub fn begin_switch_glide(&mut self, key: &str, from_checked: bool, to_checked: bool) {
        let settled = if from_checked { 1.0 } else { 0.0 };
        let prev = self.switch_anims.get(key).copied();
        self.switch_anims.insert(
            key.to_string(),
            SwitchAnim {
                pos: prev.map_or(settled, |a| a.pos.clamp(0.0, 1.0)),
                vel: prev.map_or(0.0, |a| a.vel),
                target: if to_checked { 1.0 } else { 0.0 },
                pending: false,
                pending_since: -1.0,
                confirmed: None,
            },
        );
    }

    pub fn featured_charge(&self, id: &'static str) -> f32 {
        self.featured_charges.get(id).copied().unwrap_or(0.0)
    }

    pub fn trigger_nvidia_apply(&mut self) {
        if self.nvidia_apply_phase == MorphPhase::Loading {
            return;
        }
        if !self.queue_tweak("nvidia-profile", true) {
            return;
        }
        self.nvidia_apply_phase = MorphPhase::Loading;
        self.nvidia_apply_started_at = self.live.engine.is_none().then_some(-1.0);
        push_featured_sweep(self.general_sweeps.entry("nvidia-profile").or_default());
        self.bump_general_body();
    }

    pub fn featured_sweeps(&self, id: &'static str) -> [(f32, f32); 6] {
        let Some(waves) = self.general_sweeps.get(id) else {
            return pack_featured_sweeps(&[]);
        };
        pack_featured_sweeps(waves)
    }

    pub fn any_popup_open(&self) -> bool {
        self.general_sort_open
            || self.debloat_sort_open
            || self.net_dns_open
            || self.services_filter_open
            || self.general_sort_reveal.t > 0.001
            || self.debloat_sort_reveal.t > 0.001
            || self.net_dns_reveal.t > 0.001
            || self.services_filter_reveal.t > 0.001
    }

    pub fn general_icon_glow(&self, id: &'static str) -> f32 {
        self.general_icon_glows.get(id).copied().unwrap_or(0.0)
    }

    pub fn defender_sweeps_packed(&self) -> [(f32, f32); 6] {
        pack_featured_sweeps(&self.defender_sweeps)
    }

    pub fn trigger_debloat_refresh(&mut self) {
        #[cfg(windows)]
        if self.debloat_using_real_pc {
            return self.start_live_pc_scan();
        }
        self.debloat_refresh_started_at = Some(-1.0);
    }

    pub fn is_debloat_refreshing(&self) -> bool {
        self.debloat_refresh_started_at
            .is_some_and(|started| started < 0.0 || self.now - started < 0.55)
    }

    pub fn trigger_auto_debloat(&mut self) {
        if self.debloat_auto_phase == MorphPhase::Loading {
            return;
        }
        self.debloat_auto_phase = MorphPhase::Loading;
        self.debloat_auto_started_at = Some(-1.0);
    }

    pub fn trigger_uninstall_selected(&mut self) {
        if self.debloat_uninstall_phase == MorphPhase::Loading {
            return;
        }
        let has_any = self
            .debloat_apps
            .iter()
            .any(|a| self.debloat_selected.contains(&a.id));
        if !has_any {
            return;
        }
        self.debloat_uninstall_phase = MorphPhase::Loading;
        #[cfg(windows)]
        if self.debloat_using_real_pc {
            let apps: Vec<crate::data::debloat_apps::InstalledApp> = self
                .debloat_apps
                .iter()
                .filter(|a| a.category == self.debloat_category && self.debloat_selected.contains(&a.id))
                .cloned()
                .collect();
            self.live.uninstall_requested = apps.len();
            let rx = crate::sys::debloat_win::start_uninstall_apps(apps);
            self.debloat_uninstall_rx = Some(rx);
            return;
        }
        self.debloat_uninstall_started_at = Some(-1.0);
    }

    /// Brings the sample list back, or reads the installed apps again on a real PC.
    pub fn restore_debloat_apps(&mut self) {
        #[cfg(windows)]
        if self.debloat_using_real_pc {
            return self.start_live_pc_scan();
        }
        self.debloat_apps = mock_installed_apps();
        self.debloat_selected.clear();
    }

    pub fn is_net_running(&self) -> bool {
        matches!(
            self.net_snapshot.phase,
            TestPhase::Unloaded | TestPhase::Download | TestPhase::Upload
        )
    }

    pub fn toggle_net_test(&mut self) {
        if self.is_net_running() {
            if let Some(cancel) = self.net_live_cancel.take() {
                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            self.net_live_rx = None;
            self.net_test_started_at = None;
            self.net_profile = None;
            self.net_snapshot = NetworkTestSnapshot::default();
            return;
        }
        #[cfg(windows)]
        if self.debloat_using_real_pc {
            let handle = crate::sys::network_win::start_real_network_test(self.net_dns);
            self.net_live_rx = Some(handle.rx);
            self.net_live_cancel = Some(handle.cancel);
            self.net_snapshot = NetworkTestSnapshot {
                phase: crate::data::network_test::TestPhase::Unloaded,
                ..NetworkTestSnapshot::default()
            };
            return;
        }
        self.net_run_counter = self.net_run_counter.saturating_add(1);
        let profile = build_test_run_profile(
            self.net_optimized,
            dns_preset(self.net_dns),
            self.net_run_counter,
        );
        self.net_snapshot = snapshot_for_progress(&profile, 0.01);
        self.net_profile = Some(profile);
        self.net_test_started_at = Some(-1.0);
    }

    pub fn complete_net_test_immediately(&mut self) {
        self.net_run_counter = self.net_run_counter.saturating_add(1);
        let profile = build_test_run_profile(
            self.net_optimized,
            dns_preset(self.net_dns),
            self.net_run_counter,
        );
        self.net_snapshot = snapshot_for_progress(&profile, 1.0);
        // An instantly-completed test snaps the displayed spectrum divider and latency
        // bars straight to the final snapshot values instead of gliding.
        self.net_displayed_share = self.net_snapshot.latency_share;
        self.net_displayed_bar_pcts = net_bar_targets(&self.net_snapshot);
        self.net_profile = None;
        self.net_test_started_at = None;
    }

    pub fn start_net_optimize(&mut self) {
        if self.net_optimize_phase != MorphPhase::Idle {
            return;
        }
        if self.live.engine.is_some() {
            return self.queue_net_optimize();
        }
        self.net_optimize_phase = MorphPhase::Loading;
        self.net_optimize_started_at = Some(-1.0);
    }

    pub fn start_net_reset(&mut self) {
        if self.net_reset_phase == MorphPhase::Loading {
            return;
        }
        if let Some(cancel) = self.net_live_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.net_live_rx = None;
        self.net_test_started_at = None;
        self.net_profile = None;
        if self.live.engine.is_some() {
            return self.queue_net_reset();
        }
        self.net_reset_phase = MorphPhase::Loading;
        self.net_reset_started_at = Some(-1.0);
    }

    /// Glides the storage readout and bar from what is shown now to `disk_segments`.
    pub fn glide_disk_to_segments(&mut self) {
        self.disk_anim_from_gb = self.disk_displayed_used_gb;
        self.disk_anim_to_gb = self.disk_segments.iter().map(|seg| seg.gb).sum();
        self.disk_anim_started_at = Some(self.now);
        self.disk_seg_from_gb = self.disk_displayed_gb.clone();
        self.disk_seg_to_gb = self.disk_segments.iter().map(|seg| seg.gb).collect();
        self.disk_seg_anim_started_at = Some(self.now);
    }

    /// Checked state of one category master switch exactly as `category_card` renders it.
    fn category_switch_checked(&self, cat: &ServiceCategory) -> bool {
        let (disabled, total) = self.category_counts(cat);
        total > 0 && disabled == total
    }

    /// Disabled and total units of a category, as shown in its header.
    pub fn category_counts(&self, cat: &ServiceCategory) -> (usize, usize) {
        cat.subgroups.iter().map(|sub| self.service_group_state(sub)).fold((0, 0), |(d, t), (_, dis, tot)| (d + dis, t + tot))
    }

    /// Checked state of one subgroup switch exactly as `subgroup_row` renders it.
    fn subgroup_switch_checked(&self, sub: &ServiceSubgroup) -> bool {
        self.service_group_state(sub).0 == SubgroupState::Disabled
    }

    /// Every category master + subgroup switch with its rendered checked state, in
    /// view order, so flips can be diffed before/after a service toggle.
    pub fn service_switch_roster(&self) -> Vec<(String, bool)> {
        let mut v = Vec::new();
        for cat in SERVICE_CATEGORIES {
            v.push((
                format!("cat-switch-{}", cat.title),
                self.category_switch_checked(cat),
            ));
            for sub in cat.subgroups {
                v.push((
                    format!("service-switch-{}", sub.id),
                    self.subgroup_switch_checked(sub),
                ));
            }
        }
        v
    }

    /// Retarget any category/subgroup switch whose checked state flipped since `before`,
    /// so master switches and child subgroup switches glide together instead of snapping.
    pub fn begin_flipped_service_switches(&mut self, before: &[(String, bool)]) {
        let after = self.service_switch_roster();
        for (b, a) in before.iter().zip(after.iter()) {
            if b.1 != a.1 {
                self.begin_switch_anim(&b.0, b.1);
            }
        }
    }

    pub fn toggle_defender(&mut self, next: bool) {
        if self.live.engine.is_some() {
            if self.is_switch_pending("service-defender-switch") {
                return;
            }
            if !self.queue_defender(next) {
                return;
            }
            self.play_sound(if next { SoundCue::SwitchOn } else { SoundCue::SwitchOff });
            self.begin_switch_pending("service-defender-switch", self.defender_disabled);
            self.bump_services_body();
            return;
        }
        self.play_sound(if next { SoundCue::SwitchOn } else { SoundCue::SwitchOff });
        self.begin_switch_anim("service-defender-switch", !next);
        if self.queue_defender(next) {
            self.show_defender(next);
        }
        self.bump_services_body();
    }

    pub fn toggle_service_unit(&mut self, unit_id: &'static str, disabled: bool) {
        let units = SERVICE_CATEGORIES.iter().flat_map(|c| c.subgroups).flat_map(|g| g.units);
        let picked: Vec<&'static WindowsServiceUnit> = units.filter(|u| u.id == unit_id).collect();
        if self.live.engine.is_some() {
            let subs: Vec<&'static ServiceSubgroup> = SERVICE_CATEGORIES
                .iter()
                .flat_map(|c| c.subgroups)
                .filter(|g| g.units.iter().any(|u| u.id == unit_id))
                .collect();
            let keys: Vec<String> = subs.iter().map(|g| format!("service-switch-{}", g.id)).collect();
            for k in &keys {
                if self.is_switch_pending(k) {
                    return;
                }
            }
            let ids = self.queue_services(picked, disabled);
            if ids.is_empty() {
                return;
            }
            self.play_sound(if disabled { SoundCue::SwitchOn } else { SoundCue::SwitchOff });
            for g in subs {
                let k = format!("service-switch-{}", g.id);
                let checked = self.service_group_state(g).0 == SubgroupState::Disabled;
                self.begin_switch_pending(&k, checked);
            }
            self.live.pending_service_switches = keys.clone();
            self.bump_services_body();
            return;
        }
        self.set_units(picked, disabled);
    }

    /// Applies one click to every unit it can change, moving all affected switches together.
    fn set_units(&mut self, units: Vec<&'static WindowsServiceUnit>, disabled: bool) {
        let before = self.service_switch_roster();
        let ids = self.queue_services(units, disabled);
        if !ids.is_empty() {
            self.play_sound(if disabled { SoundCue::SwitchOn } else { SoundCue::SwitchOff });
        }
        for id in ids {
            if disabled {
                self.disabled_units.insert(id);
            } else {
                self.disabled_units.remove(id);
            }
        }
        self.begin_flipped_service_switches(&before);
        self.bump_services_body();
    }

    pub fn toggle_service_subgroup(&mut self, subgroup_id: &'static str, disabled: bool) {
        if self.live.engine.is_some() {
            let sw_key = format!("service-switch-{subgroup_id}");
            if self.is_switch_pending(&sw_key) {
                return;
            }
            let groups = SERVICE_CATEGORIES.iter().flat_map(|c| c.subgroups).filter(|g| g.id == subgroup_id);
            let units = groups.flat_map(|g| self.changeable_units(g)).collect();
            let ids = self.queue_services(units, disabled);
            if ids.is_empty() {
                return;
            }
            self.play_sound(if disabled { SoundCue::SwitchOn } else { SoundCue::SwitchOff });
            let sub = SERVICE_CATEGORIES.iter().flat_map(|c| c.subgroups).find(|g| g.id == subgroup_id);
            let checked = sub.is_some_and(|g| self.service_group_state(g).0 == SubgroupState::Disabled);
            self.begin_switch_pending(&sw_key, checked);
            self.live.pending_service_switches = vec![sw_key];
            self.bump_services_body();
            return;
        }
        let groups = SERVICE_CATEGORIES.iter().flat_map(|c| c.subgroups).filter(|g| g.id == subgroup_id);
        let units = groups.flat_map(|g| self.changeable_units(g)).collect();
        self.set_units(units, disabled);
    }

    pub fn toggle_service_category(&mut self, cat_id: ServiceCategoryId, disabled: bool) {
        if self.live.engine.is_some() {
            let cat = SERVICE_CATEGORIES.iter().find(|c| c.id == cat_id);
            let Some(cat) = cat else { return };
            let master = format!("cat-switch-{}", cat.title);
            if self.is_switch_pending(&master) {
                return;
            }
            let groups = SERVICE_CATEGORIES.iter().filter(|c| c.id == cat_id).flat_map(|c| c.subgroups);
            let units = groups.flat_map(|g| self.changeable_units(g)).collect();
            let ids = self.queue_services(units, disabled);
            if ids.is_empty() {
                return;
            }
            self.play_sound(if disabled { SoundCue::SwitchOn } else { SoundCue::SwitchOff });
            let cat_checked = self.category_switch_checked(cat);
            self.begin_switch_pending(&master, cat_checked);
            let mut keys = vec![master.clone()];
            for sub in cat.subgroups {
                let k = format!("service-switch-{}", sub.id);
                let checked = self.service_group_state(sub).0 == SubgroupState::Disabled;
                self.begin_switch_pending(&k, checked);
                keys.push(k);
            }
            self.live.pending_service_switches = keys;
            self.bump_services_body();
            return;
        }
        let groups = SERVICE_CATEGORIES.iter().filter(|c| c.id == cat_id).flat_map(|c| c.subgroups);
        let units = groups.flat_map(|g| self.changeable_units(g)).collect();
        self.set_units(units, disabled);
    }

    /// Smoothly expand/collapse one service subgroup (220ms reveal + rotating chevron).
    pub fn toggle_service_subgroup_expand(&mut self, sub_id: &'static str) {
        let next = !self.expanded_subgroups.contains(sub_id);
        if next {
            self.expanded_subgroups.insert(sub_id);
        } else {
            self.expanded_subgroups.remove(sub_id);
        }
        self.subgroup_reveals.entry(sub_id).or_default().active = true;
        self.bump_services_body();
    }

    pub fn can_reset_services(&self) -> bool {
        if self.live.engine.is_some() {
            return self.defender_disabled || self.live.services_changed;
        }
        self.defender_disabled || self.disabled_units != initial_disabled_units()
    }

    pub fn reset_services(&mut self) {
        if self.queue_services_reset() {
            return;
        }
        let was_defender = self.defender_disabled;
        let before = self.service_switch_roster();
        dissolve_featured_sweeps(&mut self.defender_sweeps);
        self.defender_disabled = false;
        self.disabled_units = initial_disabled_units();
        if was_defender != self.defender_disabled {
            self.begin_switch_anim("service-defender-switch", was_defender);
        }
        self.begin_flipped_service_switches(&before);
        self.bump_services_body();
    }
}

/// Segment smooth-glide duration (500ms ease-out, matching React's
/// `transition-[width,opacity] duration-500 ease-out`).
const DISK_SEG_ANIM_SECS: f64 = 0.5;

/// React `FeaturedDitherField` sweep state: constant-velocity crest position with an
/// exponential env envelope, advanced per frame in `poll` exactly like the reference.
pub const MAX_FEATURED_SWEEPS: usize = 6;

#[derive(Clone, Copy, Debug)]
pub struct FeaturedSweep {
    pub active: bool,
    pub pos: f32,
    pub env: f32,
    pub decay_rate: f32,
}

pub fn push_featured_sweep(waves: &mut Vec<FeaturedSweep>) {
    if waves.last().is_some_and(|w| w.active && w.pos < -0.10) {
        return;
    }
    for w in waves.iter_mut() {
        if w.active {
            w.active = false;
            w.decay_rate = 5.5;
        }
    }
    if waves.len() >= MAX_FEATURED_SWEEPS {
        waves.remove(0);
    }
    waves.push(FeaturedSweep {
        active: true,
        pos: -0.32,
        env: 0.0,
        decay_rate: 5.5,
    });
}

pub fn dissolve_featured_sweeps(waves: &mut Vec<FeaturedSweep>) {
    for w in waves.iter_mut() {
        w.active = false;
        w.decay_rate = 6.5;
    }
}

fn step_featured_sweeps(waves: &mut Vec<FeaturedSweep>, dt: f32) -> bool {
    if waves.is_empty() {
        return false;
    }
    for w in waves.iter_mut() {
        if w.active {
            w.pos += dt * 1.45;
            if w.pos > 1.35 {
                w.active = false;
            }
            w.env += (1.0 - w.env) * (1.0 - (-16.0 * dt).exp());
        } else {
            // Drift forward smoothly while disintegrating like seafoam with zero backward motion
            w.pos += dt * 1.25;
            w.env *= (-w.decay_rate * dt).exp();
        }
    }
    waves.retain(|w| w.pos <= 1.45 && (w.active || w.env > 0.004));
    true
}

pub fn pack_featured_sweeps(waves: &[FeaturedSweep]) -> [(f32, f32); MAX_FEATURED_SWEEPS] {
    let mut out = [(0.0_f32, -0.3_f32); MAX_FEATURED_SWEEPS];
    for (i, w) in waves.iter().take(MAX_FEATURED_SWEEPS).enumerate() {
        out[i] = (w.env, w.pos);
    }
    out
}

/// Minimum time (seconds) a live switch visibly pauses in the middle detent (`0.5`)
/// so fast 2ms registry writes still read clearly as Off -> Middle -> On (or back to Off on error)
/// without feeling sluggish.
pub const SWITCH_MIN_PENDING_SECS: f64 = 0.13;

/// One in-flight `TearSwitch` thumb spring: Off (`0.0`) <-> Middle (`0.5`) <-> On (`1.0`).
#[derive(Clone, Copy, Debug)]
pub struct SwitchAnim {
    /// Current thumb position in `0.0` (Off) .. `0.5` (Middle / Pending) .. `1.0` (On).
    pub pos: f32,
    /// Spring velocity in units/sec.
    pub vel: f32,
    /// Active spring target (`0.0`, `0.5`, or `1.0`).
    pub target: f32,
    /// True while waiting for Windows confirmation (or finishing `SWITCH_MIN_PENDING_SECS`).
    pub pending: bool,
    /// Frame timestamp when pending started (`< 0.0` until stamped on first `poll`).
    pub pending_since: f64,
    /// Confirmed final state once the worker replies (held at `0.5` only until `SWITCH_MIN_PENDING_SECS` passes).
    pub confirmed: Option<bool>,
}

pub(crate) fn mix_oklab(a: Color, b: Color, t: f32) -> Color {
    let la = a.to_oklab();
    let lb = b.to_oklab();
    Color::from_oklab([
        la[0] + (lb[0] - la[0]) * t,
        la[1] + (lb[1] - la[1]) * t,
        la[2] + (lb[2] - la[2]) * t,
        la[3] + (lb[3] - la[3]) * t,
    ])
}

/// cubic-bezier(0.22, 1, 0.36, 1) eased fraction for the 200ms dropdown reveals.
pub fn step_menu_reveal(rev: &mut MenuReveal, open: bool, dt: f32) -> bool {
    let target = if open { 1.0_f32 } else { 0.0_f32 };
    if !rev.active && (rev.t - target).abs() <= 0.0005 && rev.v.abs() <= 0.0005 {
        if rev.t != target || rev.v != 0.0 {
            rev.t = target;
            rev.v = 0.0;
            return true;
        }
        return false;
    }
    rev.active = true;
    let omega = 23.0_f32;
    let zeta = 0.78_f32;
    let omega_d = omega * (1.0 - zeta * zeta).sqrt();
    let dt = dt.clamp(1.0 / 500.0, 0.05);

    let x0 = rev.t - target;
    let v0 = rev.v;
    let a = zeta * omega;
    let exp = (-a * dt).exp();
    let cos = (omega_d * dt).cos();
    let sin = (omega_d * dt).sin();

    let b = (v0 + a * x0) / omega_d;
    let x1 = exp * (x0 * cos + b * sin);
    let v1 = exp * (v0 * cos - ((a * v0 + omega * omega * x0) / omega_d) * sin);

    rev.t = (target + x1).clamp(0.0, 1.04);
    rev.v = v1;

    if (rev.t - target).abs() < 0.0008 && rev.v.abs() < 0.01 {
        rev.t = target;
        rev.v = 0.0;
        rev.active = false;
    }
    true
}

/// One dropdown frame: the height spring, then the drop shadow's 120ms fade over the settled box.
fn step_menu(rev: &mut MenuReveal, open: bool, dt: f32) -> bool {
    let mut moved = step_menu_reveal(rev, open, dt);
    if open && !rev.active {
        if rev.shadow < 1.0 {
            rev.shadow = (rev.shadow + dt / 0.12).min(1.0);
            moved = true;
        }
    } else if rev.shadow != 0.0 {
        rev.shadow = 0.0;
        moved = true;
    }
    moved
}

pub fn step_subgroup_reveal(rev: &mut MenuReveal, open: bool, dt: f32) -> bool {
    let target = if open { 1.0_f32 } else { 0.0_f32 };
    if !rev.active && (rev.t - target).abs() <= 0.0005 && rev.v.abs() <= 0.0005 {
        if rev.t != target || rev.v != 0.0 {
            rev.t = target;
            rev.v = 0.0;
            return true;
        }
        return false;
    }
    rev.active = true;
    let omega = 21.0_f32;
    let dt = dt.clamp(1.0 / 500.0, 0.05);
    let x0 = rev.t - target;
    let v0 = rev.v;
    let exp = (-omega * dt).exp();
    let x1 = (x0 + (v0 + omega * x0) * dt) * exp;
    let v1 = (v0 - omega * (v0 + omega * x0) * dt) * exp;
    rev.t = (target + x1).clamp(0.0, 1.0);
    rev.v = v1;

    if (rev.t - target).abs() < 0.0008 && rev.v.abs() < 0.01 {
        rev.t = target;
        rev.v = 0.0;
        rev.active = false;
    }
    true
}

/// Networking latency bar fill targets (fractions of the tallest bar) straight from
/// `LatencyBarsCard`'s `hasVal ? clamp((ms / maxBarMs), 0.16, 1) : 0.08`.
fn net_bar_targets(snap: &NetworkTestSnapshot) -> [f32; 3] {
    let max_bar = 45.0_f32
        .max(snap.unloaded_ms)
        .max(snap.download_active_delta_ms)
        .max(snap.upload_active_delta_ms);
    let ms = [
        snap.unloaded_ms,
        snap.download_active_delta_ms,
        snap.upload_active_delta_ms,
    ];
    let mut out = [0.08_f32; 3];
    for (i, m) in ms.iter().enumerate() {
        if *m > 0.0 {
            out[i] = (*m / max_bar).clamp(0.16, 1.0);
        }
    }
    out
}

/// Fallback cadence for draining a worker's channel (workers also wake the window directly).
const PENDING_WAKE: std::time::Duration = std::time::Duration::from_millis(50);

/// Frame-clock poll function wired into `AppSpec::poll`.
/// Returns `true` only when visible state changed so idle windows stay quiet.
pub fn poll(s: &mut TearState, now: f64, tx: &mut Tx) -> bool {
    let raw_dt = now - s.now;
    let dt = if raw_dt > 0.1 || raw_dt < 0.0 {
        (1.0 / 60.0) as f32
    } else {
        raw_dt.clamp(0.0, 0.05) as f32
    };
    s.now = now;
    let mut changed = s.drain_engine(now, tx);
    let debloat_auto_phase0 = s.debloat_auto_phase;
    let debloat_uninstall_phase0 = s.debloat_uninstall_phase;
    let debloat_refresh0 = s.debloat_refresh_started_at;

    // Unified dropdown height reveals (200ms cubic-bezier(0.22, 1, 0.36, 1)).
    changed |= step_menu(&mut s.general_sort_reveal, s.general_sort_open, dt);
    changed |= step_menu(&mut s.debloat_sort_reveal, s.debloat_sort_open, dt);
    changed |= step_menu(&mut s.net_dns_reveal, s.net_dns_open, dt);
    changed |= step_menu(&mut s.services_filter_reveal, s.services_filter_open, dt);

    // Services subgroup smooth 220ms expand/collapse reveals (`grid-template-rows 220ms`).
    {
        let mut stepped = false;
        for (sub_id, rev) in s.subgroup_reveals.iter_mut() {
            let sub: &'static str = sub_id;
            let open = s.expanded_subgroups.contains(sub);
            if step_subgroup_reveal(rev, open, dt) {
                stepped = true;
            }
        }
        // Scenes/tests that expand subgroups directly render fully open.
        for sub_id in s.expanded_subgroups.iter().copied() {
            if !s.subgroup_reveals.contains_key(sub_id) {
                s.subgroup_reveals.insert(sub_id, MenuReveal { t: 1.0, ..MenuReveal::default() });
                stepped = true;
            }
        }
        s.subgroup_reveals.retain(|_, rev| rev.active || rev.t > 0.001);
        if stepped {
            changed = true;
            s.services_body_dirty = true;
        }
    }

    // Sidebar indicator tap pulse and tab-switch travel animations.
    if let Some(started) = s.sidebar_tap_started_at {
        if started < 0.0 {
            s.sidebar_tap_started_at = Some(now);
            changed = true;
        } else {
            let elapsed = (now - started) as f32;
            if elapsed < 0.32 {
                changed = true;
            } else {
                s.sidebar_tap_started_at = None;
                changed = true;
            }
        }
    }
    if let Some(started) = s.sidebar_travel_started_at {
        if started < 0.0 {
            s.sidebar_travel_started_at = Some(now);
            changed = true;
        } else {
            let steps = s.active_section.index().abs_diff(s.sidebar_travel_prev_index) as f32;
            let duration = (0.44f32).min(0.29 + steps * 0.035);
            let elapsed = (now - started) as f32;
            if elapsed < duration {
                changed = true;
            } else {
                s.sidebar_travel_started_at = None;
                changed = true;
            }
        }
    }

    // 1. Simulated telemetry advances smoothly while on Home (tests and previews only)
    if s.active_section == NavSection::Home && !s.telemetry_live {
        let elapsed = (now - s.telemetry_cycle_start).max(0.0);
        if elapsed >= STEP_DURATION_SECS {
            s.telemetry_cycle_start = now - (elapsed % STEP_DURATION_SECS);
            s.telemetry_tick = s.telemetry_tick.wrapping_add(1);
            s.telemetry_prev = s.telemetry_curr.clone();
            s.telemetry_curr =
                step_telemetry(&s.telemetry_prev, s.telemetry_tick + 1, &mut s.rng);
            s.telemetry_progress = ((now - s.telemetry_cycle_start) / STEP_DURATION_SECS)
                .clamp(0.0, 1.0) as f32;
            changed = true;
        } else {
            let next_p = (elapsed / STEP_DURATION_SECS).clamp(0.0, 1.0) as f32;
            if (next_p - s.telemetry_progress).abs() >= 0.015 {
                s.telemetry_progress = next_p;
                changed = true;
            }
        }
    }

    // 2. OptimizeCard sweep & charge envelope + full-window wave
    let target_charge = if s.optimize_phase == MorphPhase::Idle {
        0.0
    } else {
        1.0
    };
    if (s.optimize_charge - target_charge).abs() > 0.002 {
        let speed = if s.optimize_phase == MorphPhase::Loading {
            1.45
        } else {
            2.2
        };
        let blend = 1.0 - (-speed * dt.max(1.0 / 60.0)).exp();
        s.optimize_charge += (target_charge - s.optimize_charge) * blend;
        changed = true;
    } else if s.optimize_charge != target_charge {
        s.optimize_charge = target_charge;
        changed = true;
    }

    if let Some(started) = s.optimize_started_at {
        let started = if started < 0.0 { s.optimize_started_at = Some(now); now } else { started };
        let t = ((now - started) / 2.2).clamp(0.0, 1.0) as f32;
        s.optimize_sweep_env = (1.0 - (t * 2.0 - 1.0).powi(2)).clamp(0.0, 1.0);
        s.optimize_sweep_pos = -0.25 + 1.60 * ease_out_cubic(t);
        if t >= 1.0 && s.live.engine.is_some() {
            // The real work decides when it is done; keep sweeping until then.
            s.optimize_started_at = Some(now);
        } else if t >= 1.0 {
            s.optimize_phase = MorphPhase::Success;
            s.optimize_started_at = None;
            s.optimize_sweep_env = 0.0;
            if crate::sys::SANDBOX {
                s.finish_sandbox_optimize();
            }
        }
        changed = true;
    }

    if let Some(started) = s.wave_started_at {
        let started = if started < 0.0 { s.wave_started_at = Some(now); now } else { started };
        let elapsed = (now - started).max(0.0) as f32;
        if elapsed >= 3.5 {
            s.wave_started_at = None;
            s.wave_elapsed = None;
        } else {
            s.wave_elapsed = Some(elapsed);
        }
        changed = true;
    }

    // 3. Disk cleanup timer + smooth 520ms ease-out count-down
    if let Some(started) = s.disk_clean_started_at {
        let started = if started < 0.0 { s.disk_clean_started_at = Some(now); changed = true; now } else { started };
        if now - started >= 0.65 {
        for seg in &mut s.disk_segments {
            if seg.id == "cache" {
                seg.gb = (seg.gb - 56.0).max(16.0);
            }
        }
        s.glide_disk_to_segments();
        s.disk_clean_phase = MorphPhase::Success;
        s.disk_clean_started_at = None;
        if crate::sys::SANDBOX {
            s.play_sound(SoundCue::Success);
            s.toast("Freed 56.0 GB");
        }
        changed = true;
        }
    }
    if let Some(started) = s.disk_anim_started_at {
        let p = ((now - started) / 0.52).clamp(0.0, 1.0) as f32;
        let eased = ease_out_cubic(p);
        s.disk_displayed_used_gb =
            s.disk_anim_from_gb + (s.disk_anim_to_gb - s.disk_anim_from_gb) * eased;
        if p >= 1.0 {
            s.disk_displayed_used_gb = s.disk_anim_to_gb;
            s.disk_anim_started_at = None;
        }
        changed = true;
    }

    // Per-segment smooth 500ms ease-out displayed-GB glide (PROMPT §5): each bar
    // segment's width follows `disk_displayed_gb` so CACHE glides in sync with the
    // 928 GB -> 872 GB count-down instead of snapping in one frame.
    if let Some(started) = s.disk_seg_anim_started_at {
        let p = ((now - started) / DISK_SEG_ANIM_SECS).clamp(0.0, 1.0) as f32;
        let eased = ease_out_cubic(p);
        for i in 0..s.disk_displayed_gb.len() {
            let from = s.disk_seg_from_gb[i];
            let to = s.disk_seg_to_gb[i];
            s.disk_displayed_gb[i] = from + (to - from) * eased;
        }
        if p >= 1.0 {
            for i in 0..s.disk_displayed_gb.len() {
                s.disk_displayed_gb[i] = s.disk_seg_to_gb[i];
            }
            s.disk_seg_anim_started_at = None;
        }
        changed = true;
    }

    // Per-segment hover dim glide opacity 1.0 <-> 0.30 over 500ms ease-out.
    {
        let targets: Vec<f32> = s
            .disk_segments
            .iter()
            .map(|seg| {
                if s.hovered_disk_segment.is_some_and(|h| h != seg.id) {
                    0.30
                } else {
                    1.0
                }
            })
            .collect();
        if s.disk_seg_dim_targets != targets {
            s.disk_seg_dim_from = s.disk_seg_dim.clone();
            s.disk_seg_dim_targets = targets.clone();
            s.disk_seg_dim_started_at = Some(now);
        }
        if let Some(started) = s.disk_seg_dim_started_at {
            let p = ((now - started) / DISK_SEG_ANIM_SECS).clamp(0.0, 1.0) as f32;
            let eased = ease_out_cubic(p);
            for i in 0..s.disk_seg_dim.len() {
                let from = s.disk_seg_dim_from[i];
                let to = s.disk_seg_dim_targets[i];
                s.disk_seg_dim[i] = from + (to - from) * eased;
            }
            if p >= 1.0 {
                for i in 0..s.disk_seg_dim.len() {
                    s.disk_seg_dim[i] = s.disk_seg_dim_targets[i];
                }
                s.disk_seg_dim_started_at = None;
            }
            changed = true;
        }
    }

    // 4. General featured sweeps & NVIDIA Apply timer: multi-wave disintegrating sweeps,
    // advanced per frame exactly like FeaturedDitherField.tsx.
    {
        let before_total: usize = s.general_sweeps.values().map(|v| v.len()).sum();
        let mut stepped_any = false;
        for waves in s.general_sweeps.values_mut() {
            if step_featured_sweeps(waves, dt) {
                stepped_any = true;
            }
        }
        let after_total: usize = s.general_sweeps.values().map(|v| v.len()).sum();
        let retired_any = before_total != after_total || s.general_sweeps.values().any(|v| v.is_empty());
        s.general_sweeps.retain(|_, waves| !waves.is_empty());
        if (stepped_any && s.active_section == NavSection::General) || retired_any {
            changed = true;
        }
        s.general_body_dirty |= stepped_any || retired_any;
    }
    if let Some(started) = s.nvidia_apply_started_at {
        let started = if started < 0.0 { s.nvidia_apply_started_at = Some(now); changed = true; now } else { started };
        let elapsed = now - started;
        if s.nvidia_apply_phase == MorphPhase::Loading && elapsed >= 0.65 {
            s.nvidia_apply_phase = MorphPhase::Success;
            s.general_enabled.insert("nvidia-profile");
            s.general_body_dirty = true;
            changed = true;
        } else if s.nvidia_apply_phase == MorphPhase::Success && elapsed >= 2.45 {
            s.nvidia_apply_phase = MorphPhase::Idle;
            s.nvidia_apply_started_at = None;
            s.general_body_dirty = true;
            changed = true;
        }
    }

    // 5. Debloat timers (refresh, auto-debloat, uninstall)
    if let Some(started) = s.debloat_refresh_started_at {
        if started < 0.0 {
            s.debloat_refresh_started_at = Some(now);
            changed = true;
        } else if now - started >= 0.55 {
            s.debloat_refresh_started_at = None;
            changed = true;
        }
    }
    if let Some(started) = s.debloat_auto_started_at {
        let started = if started < 0.0 { s.debloat_auto_started_at = Some(now); changed = true; now } else { started };
        let elapsed = now - started;
        if s.debloat_auto_phase == MorphPhase::Loading && elapsed >= 0.42 {
            let mut target_cat = s.debloat_category;
            let mut bloat_ids: Vec<String> = s
                .debloat_apps
                .iter()
                .filter(|a| a.category == target_cat && a.recommended_bloat)
                .map(|a| a.id.clone())
                .collect();
            if bloat_ids.is_empty() {
                let other = match target_cat {
                    AppCategory::Desktop => AppCategory::Store,
                    AppCategory::Store | AppCategory::Startup => AppCategory::Desktop,
                };
                let other_ids: Vec<String> = s
                    .debloat_apps
                    .iter()
                    .filter(|a| a.category == other && a.recommended_bloat)
                    .map(|a| a.id.clone())
                    .collect();
                if !other_ids.is_empty() {
                    target_cat = other;
                    bloat_ids = other_ids;
                }
            }
            if bloat_ids.is_empty() {
                s.debloat_auto_success_label = "All Clean".to_string();
            } else {
                s.debloat_category = target_cat;
                for id in &bloat_ids {
                    s.debloat_selected.insert(id.clone());
                }
                s.debloat_auto_success_label = format!("{} Selected", bloat_ids.len());
            }
            s.debloat_auto_phase = MorphPhase::Success;
            changed = true;
        } else if s.debloat_auto_phase == MorphPhase::Success && elapsed >= 2.02 {
            s.debloat_auto_phase = MorphPhase::Idle;
            s.debloat_auto_started_at = None;
            changed = true;
        }
    }
    if let Some(started) = s.debloat_uninstall_started_at {
        let started = if started < 0.0 { s.debloat_uninstall_started_at = Some(now); changed = true; now } else { started };
        let elapsed = now - started;
        if s.debloat_using_real_pc {
            if s.debloat_uninstall_phase == MorphPhase::Success && elapsed >= 1.92 {
                s.debloat_uninstall_phase = MorphPhase::Idle;
                s.debloat_uninstall_started_at = None;
                changed = true;
            }
        } else {
            if s.debloat_uninstall_phase == MorphPhase::Loading && elapsed >= 0.52 {
                let cat = s.debloat_category;
                let selected = s.debloat_selected.clone();
                s.debloat_apps
                    .retain(|a| !(a.category == cat && selected.contains(&a.id)));
                let valid: BTreeSet<String> = s.debloat_apps.iter().map(|a| a.id.clone()).collect();
                s.debloat_selected.retain(|id| valid.contains(id));
                s.debloat_uninstall_phase = MorphPhase::Success;
                changed = true;
            } else if s.debloat_uninstall_phase == MorphPhase::Success && elapsed >= 1.92 {
                s.debloat_uninstall_phase = MorphPhase::Idle;
                s.debloat_uninstall_started_at = None;
                changed = true;
            }
        }
    }

    // STEP5 live networking test drain.
    {
        let mut got = false;
        let mut finished = false;
        if let Some(rx) = s.net_live_rx.as_mut() {
            loop {
                match rx.try_recv() {
                    Ok(snap) => {
                        got = true;
                        if snap.phase == crate::data::network_test::TestPhase::Complete {
                            finished = true;
                        }
                        s.net_snapshot = snap;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        finished = true;
                        break;
                    }
                    Err(_) => break,
                }
            }
        }
        if finished {
            if let Some(cancel) = s.net_live_cancel.take() {
                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            s.net_live_rx = None;
            changed = true;
        } else if got {
            changed = true;
        } else if s.net_live_rx.is_some() {
            tx.wake_after(PENDING_WAKE);
        }
    }

    // 6. Networking bufferbloat test, optimize, and reset timers
    if s.net_test_started_at.is_some_and(|st| st < 0.0) {
        s.net_test_started_at = Some(now);
        changed = true;
    }
    if let (Some(started), Some(profile)) = (s.net_test_started_at, s.net_profile.as_ref()) {
        let p = ((now - started) / TEST_DURATION_SECS).clamp(0.0, 1.0);
        s.net_snapshot = snapshot_for_progress(profile, p);
        if p >= 1.0 {
            s.net_test_started_at = None;
            s.net_profile = None;
        }
        changed = true;
    }
    if let Some(started) = s.net_optimize_started_at {
        let started = if started < 0.0 { s.net_optimize_started_at = Some(now); changed = true; now } else { started };
        if now - started >= 0.56 {
            s.net_optimized = true;
            s.net_optimize_phase = MorphPhase::Success;
            s.net_optimize_started_at = None;
            s.net_dns = DnsPresetId::Cloudflare;
            changed = true;
        }
    }
    if let Some(started) = s.net_reset_started_at {
        let started = if started < 0.0 { s.net_reset_started_at = Some(now); changed = true; now } else { started };
        let elapsed = now - started;
        if s.net_reset_phase == MorphPhase::Loading && elapsed >= 0.48 {
            s.net_optimized = false;
            s.net_optimize_phase = MorphPhase::Idle;
            s.net_optimize_started_at = None;
            s.net_dns = DnsPresetId::Auto;
            s.net_snapshot = NetworkTestSnapshot::default();
            s.net_reset_phase = MorphPhase::Success;
            changed = true;
        } else if s.net_reset_phase == MorphPhase::Success && elapsed >= 1.78 {
            s.net_reset_phase = MorphPhase::Idle;
            s.net_reset_started_at = None;
            changed = true;
        }
    }

    // Networking smooth spectrum divider & latency bar glides: the displayed values
    // exponentially approach the live snapshot targets (reference 460ms / 360ms CSS
    // transitions) and snap once within 0.001 so they settle exactly.
    {
        let on_net = s.active_section == NavSection::Networking;
        let blend_share = 1.0 - (-7.5 * dt).exp();
        let target_share = s.net_snapshot.latency_share;
        if (s.net_displayed_share - target_share).abs() > 0.001 {
            s.net_displayed_share += (target_share - s.net_displayed_share) * blend_share;
            if on_net {
                changed = true;
            }
        } else if s.net_displayed_share != target_share {
            s.net_displayed_share = target_share;
            if on_net {
                changed = true;
            }
        }
        let blend_bar = 1.0 - (-9.5 * dt).exp();
        let bar_targets = net_bar_targets(&s.net_snapshot);
        for i in 0..3 {
            let t = bar_targets[i];
            if (s.net_displayed_bar_pcts[i] - t).abs() > 0.001 {
                s.net_displayed_bar_pcts[i] += (t - s.net_displayed_bar_pcts[i]) * blend_bar;
                if on_net {
                    changed = true;
                }
            } else if s.net_displayed_bar_pcts[i] != t {
                s.net_displayed_bar_pcts[i] = t;
                if on_net {
                    changed = true;
                }
            }
        }
    }

    // Item6 featured dither card charge: exponential approach toward ON(1)/OFF(0)
    // exactly like React `charge += (target - charge) * (1.0 - (-3.2 * dt).exp())`,
    // settling once within 0.002 of the target.
    {
        let blend = 1.0 - (-3.2 * dt).exp();
        for (id, charge) in s.featured_charges.iter_mut() {
            let target = if s.general_enabled.contains(*id) { 1.0 } else { 0.0 };
            if (target - *charge).abs() > 0.002 {
                *charge += (target - *charge) * blend;
                changed = true;
                s.general_body_dirty = true;
            } else if *charge != target {
                *charge = target;
                changed = true;
                s.general_body_dirty = true;
            }
        }
        let def_target = if s.defender_disabled { 1.0 } else { 0.0 };
        if (def_target - s.defender_charge).abs() > 0.002 {
            s.defender_charge += (def_target - s.defender_charge) * blend;
            changed = true;
            s.services_body_dirty = true;
        } else if s.defender_charge != def_target {
            s.defender_charge = def_target;
            changed = true;
            s.services_body_dirty = true;
        }
    }

    // Item6 switch springs: stamp pending dwell on the first tick, release confirmed
    // switches from the middle detent after `SWITCH_MIN_PENDING_SECS`, integrate the
    // critically-damped legs, retire settled non-pending entries, and mark only the
    // owning view dirty.
    {
        const OMEGA: f32 = 25.0;
        let mut moved = false;
        for anim in s.switch_anims.values_mut() {
            if anim.pending && anim.pending_since < 0.0 {
                anim.pending_since = now;
            }
            if anim.pending
                && let Some(final_on) = anim.confirmed
                && now - anim.pending_since >= SWITCH_MIN_PENDING_SECS
            {
                anim.pending = false;
                anim.target = if final_on { 1.0 } else { 0.0 };
                anim.confirmed = None;
            }
            let dt_s = dt.clamp(1.0 / 500.0, 0.05);
            let x0 = anim.pos - anim.target;
            let v0 = anim.vel;
            let exp = (-OMEGA * dt_s).exp();
            anim.pos = (anim.target + (x0 + (v0 + OMEGA * x0) * dt_s) * exp).clamp(0.0, 1.0);
            anim.vel = (v0 - OMEGA * (v0 + OMEGA * x0) * dt_s) * exp;
            if anim.pending || (anim.pos - anim.target).abs() > 0.002 || anim.vel.abs() > 0.01 {
                moved = true;
            }
            if !anim.pending && (anim.pos - anim.target).abs() <= 0.002 && anim.vel.abs() <= 0.01 {
                anim.pos = anim.target;
                anim.vel = 0.0;
            }
        }
        for key in s.switch_anims.keys() {
            let services = key.starts_with("service-") || key.starts_with("cat-switch-");
            let startup = key.starts_with("startup-switch-");
            if services {
                s.services_body_dirty = true;
                if s.active_section == NavSection::Services {
                    changed = true;
                }
            } else if startup {
                if !s.debloat_sort_open && !s.debloat_sort_reveal.active {
                    s.debloat_body_gen = s.debloat_body_gen.wrapping_add(1);
                }
                if s.active_section == NavSection::Debloating {
                    changed = true;
                }
            } else {
                s.general_body_dirty = true;
                if s.active_section == NavSection::General {
                    changed = true;
                }
            }
        }
        s.switch_anims.retain(|_, a| a.pending || (a.pos - a.target).abs() > 0.002 || a.vel.abs() > 0.01);
        if moved {
            changed = true;
        }
    }

    // 7. Defender crimson sweep: multi-wave disintegrating sweeps (React 1:1)
    let before_def = s.defender_sweeps.len();
    let stepped_def = step_featured_sweeps(&mut s.defender_sweeps, dt);
    let retired_def = s.defender_sweeps.len() != before_def;
    if (stepped_def && s.active_section == NavSection::Services) || retired_def {
        changed = true;
    }
    s.services_body_dirty |= stepped_def || retired_def;

    // STEP1C smooth blue icon glows for enabled General tweaks.
    {
        let blend = 1.0 - (-10.0 * dt).exp();
        let on_general = s.active_section == NavSection::General;
        for id in s.general_enabled.iter() {
            s.general_icon_glows.entry(*id).or_insert(0.0);
        }
        let mut moved = false;
        let ids: Vec<&'static str> = s.general_icon_glows.keys().copied().collect();
        for id in ids {
            let target = if s.general_enabled.contains(id) { 1.0 } else { 0.0 };
            let Some(val) = s.general_icon_glows.get_mut(id) else { continue };
            if (target - *val).abs() > 0.002 {
                *val += (target - *val) * blend;
                moved = true;
            } else if *val != target {
                *val = target;
                moved = true;
            }
        }
        s.general_icon_glows.retain(|id, val| s.general_enabled.contains(*id) || *val > 0.002);
        s.general_body_dirty |= moved;
        if moved && on_general {
            changed = true;
        }
    }

    // STEP3 smooth Services status badge vanish behind switch.
    {
        let on_services = s.active_section == NavSection::Services;
        let blend_in = 1.0 - (-14.0 * dt).exp();
        let blend_out = 1.0 - (-16.0 * dt).exp();
        let mut badge_moved = false;

        let defender_visible = s.defender_disabled;
        {
            let entry = s.service_badge_anims.entry("defender").or_insert(StatusBadgeAnim {
                t: 0.0,
                last_text: String::new(),
                last_is_danger: false,
                last_is_partial: false,
            });
            if defender_visible {
                entry.last_text = "Disabled".to_string();
                entry.last_is_danger = true;
                entry.last_is_partial = false;
                if (1.0 - entry.t).abs() > 0.002 {
                    entry.t += (1.0 - entry.t) * blend_in;
                    badge_moved = true;
                } else if entry.t != 1.0 {
                    entry.t = 1.0;
                    badge_moved = true;
                }
            } else {
                if entry.t.abs() > 0.002 {
                    entry.t -= entry.t * blend_out;
                    badge_moved = true;
                } else if entry.t != 0.0 {
                    entry.t = 0.0;
                    badge_moved = true;
                }
            }
        }

        for category in crate::data::services::SERVICE_CATEGORIES {
            for sub in category.subgroups {
                if sub.unavailable_reason.is_some() || sub.units.is_empty() {
                    continue;
                }
                let (state, dis, tot) = s.service_group_state(sub);
                let visible = matches!(state, crate::data::services::SubgroupState::Disabled | crate::data::services::SubgroupState::Partial);
                let key = sub.id;
                let entry = s.service_badge_anims.entry(key).or_insert(StatusBadgeAnim {
                    t: 0.0,
                    last_text: String::new(),
                    last_is_danger: false,
                    last_is_partial: false,
                });
                if visible {
                    let text = match state {
                        crate::data::services::SubgroupState::Disabled => "Disabled".to_string(),
                        crate::data::services::SubgroupState::Partial => format!("Partial {dis}/{tot}"),
                        _ => String::new(),
                    };
                    entry.last_text = text;
                    entry.last_is_danger = false;
                    entry.last_is_partial = matches!(state, crate::data::services::SubgroupState::Partial);
                    if (1.0 - entry.t).abs() > 0.002 {
                        entry.t += (1.0 - entry.t) * blend_in;
                        badge_moved = true;
                    } else if entry.t != 1.0 {
                        entry.t = 1.0;
                        badge_moved = true;
                    }
                } else {
                    if entry.t.abs() > 0.002 {
                        entry.t -= entry.t * blend_out;
                        badge_moved = true;
                    } else if entry.t != 0.0 {
                        entry.t = 0.0;
                        badge_moved = true;
                    }
                }
            }
        }
        s.service_badge_anims.retain(|_, anim| anim.t > 0.002);
        s.services_body_dirty |= badge_moved;
        if badge_moved && on_services {
            changed = true;
        }
    }

    // STEP2/STEP4 real PC debloat scan event drain.
    #[cfg(windows)]
    {
        let mut events = 0;
        let mut scan_finished = false;
        if let Some(rx) = s.debloat_scan_rx.as_mut() {
            while events < 16 {
                match rx.try_recv() {
                    Ok(event) => {
                        events += 1;
                        match event {
                            crate::sys::debloat_win::ScanEvent::DesktopApps(list) => {
                                s.debloat_apps
                                    .retain(|a| a.category != crate::data::debloat_apps::AppCategory::Desktop);
                                s.debloat_apps.extend(list);
                            }
                            crate::sys::debloat_win::ScanEvent::StoreApps(list) => {
                                s.debloat_apps
                                    .retain(|a| a.category != crate::data::debloat_apps::AppCategory::Store);
                                s.debloat_apps.extend(list);
                            }
                            crate::sys::debloat_win::ScanEvent::IconReady { id, width, height, rgba } => {
                                let px = rune::Pixels::from_rgba(width, height, rgba);
                                s.debloat_icons.insert(id, px);
                            }
                            crate::sys::debloat_win::ScanEvent::Done => {
                                s.debloat_loading = false;
                                scan_finished = true;
                                break;
                            }
                        }
                        changed = true;
                    }
                    Err(err) => {
                        if matches!(err, std::sync::mpsc::TryRecvError::Disconnected) {
                            s.debloat_loading = false;
                            scan_finished = true;
                        }
                        break;
                    }
                }
            }
        }
        if scan_finished {
            s.debloat_scan_rx = None;
            s.refresh_disk_segments();
            changed = true;
            s.debloat_body_gen = s.debloat_body_gen.wrapping_add(1);
        } else if events > 0 {
            changed = true;
            s.debloat_body_gen = s.debloat_body_gen.wrapping_add(1);
        } else if s.debloat_scan_rx.is_some() {
            tx.wake_after(PENDING_WAKE);
        }
    }
    if let Some(rx) = s.debloat_uninstall_rx.as_mut() {
        let mut got = false;
        let mut removed: Vec<String> = Vec::new();
        loop {
            match rx.try_recv() {
                Ok(ids) => {
                    got = true;
                    removed.extend(ids);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    got = true;
                    break;
                }
                Err(_) => break,
            }
        }
        if got {
            s.debloat_apps.retain(|a| !removed.contains(&a.id));
            s.debloat_selected.retain(|id| !removed.contains(id));
            s.debloat_uninstall_rx = None;
            let failed = s.live.uninstall_requested.saturating_sub(removed.len());
            if removed.is_empty() {
                s.debloat_uninstall_phase = crate::ui::MorphPhase::Idle;
            } else {
                s.debloat_uninstall_phase = crate::ui::MorphPhase::Success;
                s.debloat_uninstall_started_at = Some(now - 0.52);
            }
            match failed {
                0 => s.play_sound(SoundCue::Success),
                1 => s.fail("1 app was not removed"),
                n => s.fail(format!("{n} apps were not removed")),
            }
            s.refresh_disk_segments();
            changed = true;
            s.debloat_body_gen = s.debloat_body_gen.wrapping_add(1);
        } else {
            tx.wake_after(PENDING_WAKE);
        }
    }
    if s.debloat_auto_phase != debloat_auto_phase0
        || s.debloat_uninstall_phase != debloat_uninstall_phase0
        || s.debloat_refresh_started_at != debloat_refresh0
    {
        s.debloat_body_gen = s.debloat_body_gen.wrapping_add(1);
    }

    // STEP3 Services category icon glows and Defender shield red glow.
    {
        let blend = 1.0 - (-10.0 * dt).exp();
        let on_services = s.active_section == NavSection::Services;
        let def_target = if s.defender_disabled { 1.0 } else { 0.0 };
        if (def_target - s.defender_icon_glow).abs() > 0.002 {
            s.defender_icon_glow += (def_target - s.defender_icon_glow) * blend;
            s.services_body_dirty = true;
            if on_services { changed = true; }
        } else if s.defender_icon_glow != def_target {
            s.defender_icon_glow = def_target;
            s.services_body_dirty = true;
            if on_services { changed = true; }
        }
        for category in crate::data::services::SERVICE_CATEGORIES {
            let (disabled_in_cat, total_units) = s.category_counts(category);
            let all_disabled = total_units > 0 && disabled_in_cat == total_units;
            let target = if all_disabled { 1.0 } else { 0.0 };
            let key = category.title;
            let val = s.service_cat_glows.entry(key).or_insert(0.0);
            if (target - *val).abs() > 0.002 {
                *val += (target - *val) * blend;
                s.services_body_dirty = true;
                if on_services { changed = true; }
            } else if *val != target {
                *val = target;
                s.services_body_dirty = true;
                if on_services { changed = true; }
            }
        }
    }

    // STEP1 smooth ButtonMorphAnim sync for all morph buttons.
    {
        use MorphPhase::{Idle, Loading, Success};
        let mut step = |key, label: &str, secondary, phase, icon, height, ambient| {
            step_button_morph(&mut s.button_morphs, key, label, secondary, phase, icon, height, ambient, dt)
        };
        let (label, icon) = match s.optimize_phase {
            Idle => ("Run", true),
            Loading => ("Running…", false),
            Success => ("Optimized", true),
        };
        let mut moved = step("optimize-btn", label, None, s.optimize_phase, icon, 26.0, false);
        let (label, icon) = match s.disk_clean_phase {
            Idle => ("Clean up", true),
            Loading => ("Cleaning…", false),
            Success => ("Cleaned", true),
        };
        moved |= step("disk-cleanup-btn", label, None, s.disk_clean_phase, icon, 26.0, false);
        let (label, icon) = match s.nvidia_apply_phase {
            Idle if s.general_enabled.contains("nvidia-profile") => ("Reapply", false),
            Idle => ("Apply", false),
            Loading => ("Applying…", false),
            Success => ("Applied", true),
        };
        let nvidia_moved = step("nvidia-profile-apply", label, None, s.nvidia_apply_phase, icon, 26.0, false);
        s.general_body_dirty |= nvidia_moved;
        moved |= nvidia_moved;
        let (label, icon) = match s.debloat_auto_phase {
            Idle => ("Auto Debloat", true),
            Loading => ("Scanning…", false),
            Success => (s.debloat_auto_success_label.as_str(), true),
        };
        let auto_morph_moved = step("debloat-auto-button", label, None, s.debloat_auto_phase, icon, 32.0, false);
        let phase = s.debloat_uninstall_phase;
        // Nothing selected is the usual case, and then there is no list to go through.
        let selected = if phase == Idle && !s.debloat_selected.is_empty() {
            let in_view = |a: &&InstalledApp| a.category == s.debloat_category && s.debloat_selected.contains(&a.id);
            s.debloat_apps.iter().filter(in_view).count()
        } else {
            0
        };
        let count = (selected > 0).then(|| selected.to_string());
        let (label, icon, ambient) = match phase {
            Idle => ("Uninstall", true, selected > 0),
            Loading => ("Removing…", false, true),
            Success => ("Removed", true, false),
        };
        let uninstall_morph_moved = step("debloat-uninstall-button", label, count, phase, icon, 32.0, ambient);
        let (label, icon) = match s.net_optimize_phase {
            Idle => ("Optimize Network", true),
            Loading => ("Optimizing…", false),
            Success => ("Optimized", true),
        };
        moved |= step("network-optimize-btn", label, None, s.net_optimize_phase, icon, 31.0, false);
        let (label, icon) = match s.net_reset_phase {
            Idle | Success => ("Reset", true),
            Loading => ("Resetting…", false),
        };
        moved |= step("network-reset-btn", label, None, s.net_reset_phase, icon, 31.0, false);

        let net_running = s.is_net_running();
        let run_label = if net_running {
            format!("Stop · {}%", (s.net_snapshot.progress * 100.0).round() as i32)
        } else if s.net_snapshot.phase == crate::data::network_test::TestPhase::Complete {
            "Run again".to_string()
        } else {
            "Run test".to_string()
        };
        // The percentage counts up in place; only a change of wording swaps the label.
        if net_running
            && let Some(a) = s.button_morphs.get_mut("network-run-test-btn")
            && a.target_label.starts_with("Stop")
        {
            a.target_label.clone_from(&run_label);
        }
        moved |= step_button_morph(
            &mut s.button_morphs, "network-run-test-btn", &run_label, None, Idle, true, 31.0, net_running, dt,
        );
        if let Some(a) = s.button_morphs.get_mut("network-run-test-btn")
            && a.swap_stage == 0
        {
            a.shown_label = run_label;
        }
        moved |= auto_morph_moved || uninstall_morph_moved;
        if moved {
            changed = true;
        }
        if s.active_section == NavSection::Debloating && (auto_morph_moved || uninstall_morph_moved) {
            s.debloat_body_gen = s.debloat_body_gen.wrapping_add(1);
        }
    }

    // STEP4 Apple Liquid Glass cursor-tracking hover: damped silk-in / liquid melt-out.
    {
        let mut body_hover_moved = false;
        for (gk, g) in s.glass_hovers.iter_mut() {
            let target_i = if g.hovered { 1.0 } else { 0.0 };
            let rate_i = if g.hovered { 15.0 } else { 7.5 };
            let blend_i = 1.0 - (-rate_i * dt).exp();
            let blend_p = 1.0 - (-14.0 * dt).exp();
            let mut moved = false;
            if (g.intensity - target_i).abs() > 0.002 {
                g.intensity += (target_i - g.intensity) * blend_i;
                moved = true;
            } else if g.intensity != target_i {
                g.intensity = target_i;
                moved = true;
            }
            if (g.cur_x - g.target_x).abs() > 0.002 {
                g.cur_x += (g.target_x - g.cur_x) * blend_p;
                moved = true;
            } else if g.cur_x != g.target_x {
                g.cur_x = g.target_x;
                moved = true;
            }
            if (g.cur_y - g.target_y).abs() > 0.002 {
                g.cur_y += (g.target_y - g.cur_y) * blend_p;
                moved = true;
            } else if g.cur_y != g.target_y {
                g.cur_y = g.target_y;
                moved = true;
            }
            if moved {
                changed = true;
                body_hover_moved |= !is_chrome_hover(gk);
            }
        }
        s.glass_hovers.retain(|_, g| g.hovered || g.intensity > 0.002);
        if body_hover_moved {
            match s.active_section {
                NavSection::General => s.general_body_dirty = true,
                NavSection::Services => s.services_body_dirty = true,
                NavSection::Debloating if !s.debloat_sort_open && !s.debloat_sort_reveal.active => {
                    s.debloat_body_gen = s.debloat_body_gen.wrapping_add(1);
                }
                _ => {}
            }
        }
    }

    // STEP3 real live telemetry drain and Home progress smoothing.
    if s.telemetry_live {
        if let Some(rx) = s.telemetry_rx.as_mut() {
            while let Ok(sample) = rx.try_recv() {
                if !s.telemetry_live_seeded {
                    s.telemetry_prev = crate::data::telemetry::snapshot_from_first_sample(sample);
                    s.telemetry_curr = s.telemetry_prev.clone();
                    s.telemetry_live_seeded = true;
                    s.telemetry_cycle_start = now;
                    s.telemetry_progress = 1.0;
                    changed = true;
                } else if s.telemetry_curr.matches_sample(&sample) {
                    // Nothing moved since the last sample: stay settled instead of redrawing.
                    s.telemetry_prev = s.telemetry_curr.clone();
                } else {
                    s.telemetry_prev = s.telemetry_curr.clone();
                    s.telemetry_curr = crate::data::telemetry::push_live_sample(&s.telemetry_prev, sample);
                    s.telemetry_tick += 1;
                    s.telemetry_cycle_start = now;
                    s.telemetry_progress = 0.0;
                }
            }
        }
        if s.active_section == NavSection::Home {
            let next_p = (((now - s.telemetry_cycle_start) / 1.0).clamp(0.0, 1.0)) as f32;
            if next_p != s.telemetry_progress {
                s.telemetry_progress = next_p;
                changed = true;
            }
            // The sampling thread wakes the window itself; this is only a safety net.
            tx.wake_after(std::time::Duration::from_millis(500));
        }
    }

    // Memoized bodies: anything that animated inside one rebuilds it, but never while that
    // view's dropdown is open or moving.
    if s.general_body_dirty && !s.general_sort_open && !s.general_sort_reveal.active {
        s.bump_general_body();
        changed |= s.active_section == NavSection::General;
    }
    if s.services_body_dirty && !s.services_filter_open && !s.services_filter_reveal.active {
        s.bump_services_body();
        changed |= s.active_section == NavSection::Services;
    }

    changed
}
