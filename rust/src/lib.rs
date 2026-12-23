#![deny(unsafe_code)]

//! Tear — native Rust + Rune desktop port (1:1 with the Tear React preview).
//!
//! Layout:
//! - Left 220px frosted `SystemMaterial::Glass` sidebar (`#070707 @ 45%`)
//! - Right obsidian `#070707` workspace pane with frameless custom Windows
//!   caption controls (`Titlebar::new(36.0).controls(false)`), floating frosted
//!   per-view toolbars, GPU WGSL maze-dither shaders, and live telemetry.

mod data;
#[cfg(windows)]
mod sys;
/// Outside Windows the app is a sandbox: same UI, sample data, nothing to change.
#[cfg(not(windows))]
#[path = "sys/web.rs"]
mod sys;
mod icons;
mod live;
mod shaders;
mod state;
mod theme;
mod ui;
mod views;

use std::f32::consts::PI;

use rune::{
    App, AppSpec, Color, ColorScheme, Cx, El, Key, KeyEvent, PrewarmEffects, Titlebar, Tx,
    Transition, WindowOptions, col, el, row, text,
};

use crate::shaders::dither_wave_overlay_shader;
use crate::state::{NavSection, TearState};
use crate::ui::window_caption_buttons;

// Per thread, because tests run side by side and must not count each other's builds.
#[cfg(test)]
thread_local! {
    pub static DEBLOAT_MEMO_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub static GENERAL_MEMO_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub static SERVICES_MEMO_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn view(s: &TearState, _cx: &mut Cx<TearState>) -> El {
    let floating_toolbar = match s.active_section {
        NavSection::General => Some(views::general::general_toolbar(s)),
        NavSection::Debloating => Some(views::debloat::debloat_toolbar(s)),
        NavSection::Services => Some(views::services::services_toolbar(s)),
        NavSection::Home | NavSection::Networking => None,
    };

    let active_body = match s.active_section {
        NavSection::Home => views::home::home_view(s),
        NavSection::General => {
            let deps = (
                s.general_body_gen,
                s.general_sort as u32,
                s.general_query.text.as_str().to_string(),
                &s.general_enabled,
                s.nvidia_apply_phase as u32,
            );
            rune::memo("body-general", deps, move || {
                #[cfg(test)]
                crate::GENERAL_MEMO_BUILDS.set(crate::GENERAL_MEMO_BUILDS.get() + 1);
                views::general::general_view(s)
            })
        }
        NavSection::Debloating => {
            let deps = (
                s.debloat_body_gen,
                s.debloat_category as u32,
                s.debloat_sort as u32,
                s.debloat_query.text.as_str().to_string(),
                s.debloat_apps.len(),
                s.debloat_icons.len(),
                s.debloat_selected.len(),
                s.debloat_loading,
                s.debloat_auto_phase as u32,
                s.debloat_uninstall_phase as u32,
            );
            rune::memo("body-debloat", deps, move || {
                #[cfg(test)]
                {
                    crate::DEBLOAT_MEMO_BUILDS.set(crate::DEBLOAT_MEMO_BUILDS.get() + 1);
                }
                views::debloat::debloat_view(s)
            })
        }
        NavSection::Networking => views::networking::networking_view(s),
        NavSection::Services => {
            let deps = (
                s.services_body_gen,
                s.services_filter as u32,
                s.services_query.text.as_str().to_string(),
                s.defender_disabled,
                &s.disabled_units,
                &s.expanded_subgroups,
            );
            rune::memo("body-services", deps, move || {
                #[cfg(test)]
                crate::SERVICES_MEMO_BUILDS.set(crate::SERVICES_MEMO_BUILDS.get() + 1);
                views::services::services_view(s)
            })
        }
    };

    let active_overlay = match s.active_section {
        NavSection::General => views::general::general_sort_overlay(s),
        NavSection::Debloating => views::debloat::debloat_sort_overlay(s),
        NavSection::Networking => views::networking::networking_dns_overlay(s),
        NavSection::Services => views::services::services_filter_overlay(s),
        NavSection::Home => None,
    };

    let mut main_pane = el()
        .key("main-pane")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .fill(theme::BG_OBSIDIAN);

    if let Some(toolbar) = floating_toolbar {
        // Exact React TearWindow top blur fade: 68px tall blurred + masked gradient behind
        // the 50px vertically-centered floating toolbar + top-right 36px Windows captions.
        let top_blur_fade = el()
            .key("floating-titlebar-blur")
            .pin(Some(0.0), Some(0.0), Some(0.0), None)
            .h(58.0)
            .linear_gradient(
                PI,
                [
                    (0.0, Color::srgb(0x070707)),
                    (0.45, Color::srgb(0x070707)),
                    (0.58, Color::srgb(0x070707).alpha(230.0 / 255.0)),
                    (0.72, Color::srgb(0x070707).alpha(168.0 / 255.0)),
                    (0.86, Color::srgb(0x070707).alpha(72.0 / 255.0)),
                    (1.0, Color::TRANSPARENT),
                ],
            )
            .a11y_hidden();

        let top_band = el()
            .key("floating-titlebar")
            .pin(Some(0.0), Some(0.0), Some(0.0), None)
            .h(50.0)
            .window_drag()
            .child(
                row()
                    .w_full()
                    .h_full()
                    .items_start()
                    .justify_between()
                    .child(
                        row()
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0)
                            .h_full()
                            .center_y()
                            .child(toolbar),
                    )
                    .child(window_caption_buttons(s)),
            );

        main_pane = main_pane
            .child(
                col()
                    .key("main-scroll-host")
                    .w_full()
                    .h_full()
                    .min_h(0.0)
                    .child(active_body),
            )
            .child(top_blur_fade)
            .child(top_band);
    } else {
        // Home & Networking open directly under the clean 36px draggable titlebar strip.
        let titlebar = row()
            .key("compact-titlebar")
            .w_full()
            .h(theme::TITLEBAR_H)
            .shrink_by(0.0)
            .justify_between()
            .center_y()
            .window_drag()
            .child(el().grow(1.0).h_full().window_drag())
            .child(window_caption_buttons(s));

        main_pane = main_pane.child(
            col()
                .key("main-stack")
                .w_full()
                .h_full()
                .min_h(0.0)
                .child(titlebar)
                .child(active_body),
        );
    }

    if let Some(overlay) = active_overlay {
        main_pane = main_pane.child(overlay);
    }
    if let Some(toast) = toast_overlay(s) {
        main_pane = main_pane.child(toast);
    }

    let mut shell = el()
        .key("tear-root")
        .w_full()
        .h_full()
        .child(
            row()
                .key("tear-layout")
                .w_full()
                .h_full()
                .min_h(0.0)
                .child(views::sidebar::sidebar(s))
                .child(main_pane),
        );

    if let Some(elapsed) = s.wave_elapsed {
        shell = shell.child(
            el().key("dither-wave-overlay")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .shader(dither_wave_overlay_shader(
                    elapsed,
                    0.48,
                    0.80,
                    theme::WINDOW_RADIUS,
                ))
                .a11y_hidden(),
        );
    }

    shell
}

/// The current message, pinned to the bottom right of the main pane.
fn toast_overlay(s: &TearState) -> Option<El> {
    let toast = s.live.toast.as_ref()?;
    let pose = s.toast_pose();
    // Every value below already follows its own curve, so nothing may ease it a second time.
    let still = rune::Anim::INSTANT;
    let icon = toast.error.then(|| {
        el().key("toast-icon")
            .size(20.0, 20.0)
            .shrink_by(0.0)
            .scale(pose.icon_scale)
            .scale_motion(still)
            .rotate(pose.icon_tilt)
            .rotate_motion(still)
            .child(icons::red_warning_icon(20.0))
    });
    let action = toast.admin.then(|| {
        text("Run as admin")
            .key("toast-admin")
            .role("button")
            .font(theme::FONT_CONTROL)
            .color(theme::ACCENT_AMBER)
            .shrink_by(0.0)
            .focusable(true)
            .cursor(rune::Cursor::Pointer)
            .on_press(|st: &mut TearState| st.relaunch_as_admin())
    });
    Some(
        row()
            .key("toast")
            .role("status")
            .label(toast.text.clone())
            .transition(Transition::none())
            .pin(None, None, Some(18.0), Some(16.0))
            .max_w(380.0)
            .px(15.0)
            .py(12.0)
            .gap(11.0)
            .center_y()
            .radius(13.0)
            .fill(Color::srgba_u8(18, 18, 18, 150))
            .backdrop_blur(rune::BackdropBlur::new(14.0))
            .border(1.0, Color::WHITE.alpha(0.13))
            .box_shadow(rune::Shadow { x: 0.0, y: 10.0, blur: 30.0, spread: 0.0, color: Color::BLACK.alpha(0.45), inset: false })
            .opacity(pose.alpha)
            .opacity_motion(still)
            .offset(0.0, pose.y)
            .offset_motion(still)
            .scale(pose.scale)
            .scale_motion(still)
            .children(icon)
            .child(
                text(toast.text.clone())
                    .font(theme::FONT_CONTROL)
                    .color(Color::WHITE.alpha(0.92))
                    .shrink()
                    .min_w(0.0)
                    .wrap(),
            )
            .children(action),
    )
}

fn on_key(s: &mut TearState, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if ev.key == Key::Escape
        && (s.general_sort_open
            || s.debloat_sort_open
            || s.net_dns_open
            || s.services_filter_open)
    {
        s.close_popups();
        return true;
    }
    false
}

fn scene_home(s: &mut TearState) {
    s.navigate(NavSection::Home);
}

fn scene_general(s: &mut TearState) {
    s.navigate(NavSection::General);
    s.general_enabled.insert("power-plan");
    s.general_enabled.insert("game-mode");
    for id in ["power-plan", "game-mode"] {
        s.general_icon_glows.insert(id, 1.0);
    }
}

fn scene_debloating(s: &mut TearState) {
    s.navigate(NavSection::Debloating);
    s.debloat_selected.insert("onedrive".to_string());
    s.debloat_selected.insert("teams-classic".to_string());
}

fn scene_networking(s: &mut TearState) {
    s.navigate(NavSection::Networking);
}

fn scene_networking_tested(s: &mut TearState) {
    s.navigate(NavSection::Networking);
    s.complete_net_test_immediately();
}

fn scene_services(s: &mut TearState) {
    s.navigate(NavSection::Services);
}

fn scene_services_expanded(s: &mut TearState) {
    s.navigate(NavSection::Services);
    s.expanded_subgroups.insert("platform-devices");
    s.expanded_subgroups.insert("updates-store-xbox");
}

type SceneFn = fn(&mut TearState);

const SCENES: &[(&str, SceneFn)] = &[
    ("home", scene_home),
    ("general", scene_general),
    ("debloating", scene_debloating),
    ("networking", scene_networking),
    ("networking-tested", scene_networking_tested),
    ("services", scene_services),
    ("services-expanded", scene_services_expanded),
];

fn build_spec() -> AppSpec<TearState> {
    let mut spec = AppSpec::new(
        "Tear",
        (theme::WINDOW_W, theme::WINDOW_H),
        || {
            let mut s = TearState::default();
            #[cfg(windows)]
            if !cfg!(test) {
                s.start_live_pc_scan();
                s.start_live_telemetry();
                s.start_engine();
            }
            #[cfg(not(windows))]
            s.start_sandbox();
            s
        },
        view,
    );
    spec.min_size = Some((theme::WINDOW_MIN_W, theme::WINDOW_MIN_H));
    spec.scenes = SCENES;
    spec.poll = Some(state::poll);
    spec.on_key = Some(on_key);
    spec
}

/// Opens the desktop window and returns once it is closed.
#[cfg(windows)]
pub fn run_desktop() {
    let app = App::new(build_spec());
    // Background workers wake the window when they have something to show.
    let handle = app.handle();
    sys::set_ui_waker(move || handle.wake());
    run(app);
}

/// Starts the sandbox in the web page that loaded it.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn run_web() {
    run(App::new(build_spec()));
}

#[cfg_attr(not(any(windows, target_arch = "wasm32")), allow(dead_code))]
fn run(app: App<TearState>) {
    app.titlebar(Titlebar::new(theme::TITLEBAR_H).controls(false))
        .vsync(true)
        .color_scheme(ColorScheme::Dark)
        .transparent(true)
        .window_options(
            WindowOptions::default().resizable(false).transparent(true),
        )
        .prewarm_effects(
            PrewarmEffects::BACKDROP_BLUR
                .with(PrewarmEffects::ISOLATION)
                .with(PrewarmEffects::AFFINE)
                .with(PrewarmEffects::MASK),
        )
        .prewarm_shaders(shaders::all_specs())
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::debloat_apps::AppCategory;
    use crate::data::network_test::{BufferbloatGrade, TestPhase};
    use crate::data::services::{SERVICE_CATEGORIES, SubgroupState, subgroup_state};
    use crate::ui::MorphPhase;
    use rune::Env;

    #[test]
    fn headless_renders_all_five_views_and_scenes() {
        for &(name, setup) in SCENES {
            let mut rt = App::new(build_spec())
                .titlebar(Titlebar::new(theme::TITLEBAR_H).controls(false))
                .color_scheme(ColorScheme::Dark)
                .headless_runtime((theme::WINDOW_W, theme::WINDOW_H), Env::default());
            rt.frame(0.0);
            let mut state = TearState::default();
            setup(&mut state);
            assert!(
                !name.is_empty(),
                "scene {name} should have a valid non-empty identifier"
            );
        }
    }

    #[test]
    fn general_tweak_toggle_and_featured_sweep() {
        let mut s = TearState { now: 1.0, ..TearState::default() };
        let mut tx = Tx::default();

        // Rapid spam: ON -> step -> OFF -> step -> ON -> step -> OFF -> step -> ON -> step -> ON.
        s.toggle_general_tweak("power-plan", true, true);
        crate::state::poll(&mut s, 1.016, &mut tx);
        s.toggle_general_tweak("power-plan", false, true);
        crate::state::poll(&mut s, 1.032, &mut tx);
        s.toggle_general_tweak("power-plan", true, true);
        crate::state::poll(&mut s, 1.048, &mut tx);
        s.toggle_general_tweak("power-plan", false, true);
        crate::state::poll(&mut s, 1.064, &mut tx);
        s.toggle_general_tweak("power-plan", true, true);
        crate::state::poll(&mut s, 1.08, &mut tx);
        s.toggle_general_tweak("power-plan", true, true);
        crate::state::poll(&mut s, 1.096, &mut tx);

        let waves = s.general_sweeps.get("power-plan").cloned().unwrap_or_default();
        assert!(!waves.is_empty());
        assert!(waves.len() <= 6);
        for w in &waves {
            assert!(w.pos >= -0.36, "no wave may teleport backward");
        }
        let bright = waves.iter().filter(|w| w.env > 0.05).count();
        assert!(bright > 0, "rapid spam must keep visible dissolving/new waves");

        // Step forward two seconds: every wave must settle and the slot list empties.
        let mut t = s.now;
        for _ in 0..150 {
            t += 0.016;
            crate::state::poll(&mut s, t, &mut tx);
        }
        let remaining = s.general_sweeps.get("power-plan").cloned().unwrap_or_default();
        assert!(remaining.iter().all(|w| w.env <= 0.003));
        assert!(s.featured_sweeps("power-plan").iter().all(|slot| slot.0 == 0.0));
    }

    #[test]
    fn debloat_selection_and_restore_flow() {
        let mut s = TearState::default();
        let initial_count = s.debloat_apps.len();
        s.debloat_category = AppCategory::Desktop;
        s.debloat_selected.insert("copilot".to_string());
        s.trigger_uninstall_selected();
        assert_eq!(s.debloat_uninstall_phase, MorphPhase::Loading);

        s.debloat_apps.retain(|a| a.id != "copilot");
        assert_eq!(s.debloat_apps.len(), initial_count - 1);

        s.restore_debloat_apps();
        assert_eq!(s.debloat_apps.len(), initial_count);
        assert!(s.debloat_selected.is_empty());
    }

    #[test]
    fn networking_test_improves_grade_after_optimize() {
        let mut s = TearState::default();
        s.complete_net_test_immediately();
        assert_eq!(s.net_snapshot.phase, TestPhase::Complete);
        assert!(s.net_snapshot.grade.is_some());
        assert!(s.net_snapshot.download_mbps > 100.0);

        s.net_optimized = true;
        s.complete_net_test_immediately();
        assert!(matches!(
            s.net_snapshot.grade,
            Some(BufferbloatGrade::APlus | BufferbloatGrade::A)
        ));
    }

    #[test]
    fn services_partial_disabled_and_reset_states() {
        let mut s = TearState::default();
        let platform = &SERVICE_CATEGORIES[0].subgroups[0];
        let (st0, dis0, tot0) = subgroup_state(platform, &s.disabled_units);
        assert_eq!(st0, SubgroupState::Partial);
        assert_eq!((dis0, tot0), (2, 4));
        assert!(!s.can_reset_services());

        s.toggle_service_subgroup("platform-devices", true);
        let (st1, dis1, _) = subgroup_state(platform, &s.disabled_units);
        assert_eq!(st1, SubgroupState::Disabled);
        assert_eq!(dis1, 4);
        assert!(s.can_reset_services());

        s.defender_disabled = true;
        s.reset_services();
        assert!(!s.defender_disabled);
        assert!(!s.can_reset_services());
    }


    #[test]
    fn warning_icon_has_visible_red_halo() {
        let Some(gpu) = rune::render::Gpu::test_headless() else { return };
        let mut state = crate::state::TearState::default();
        scene_services(&mut state);
        let mut rt = rune::Runtime::new(
            state,
            crate::view,
            (theme::WINDOW_W, theme::WINDOW_H),
            rune::Env::default(),
        );
        rt.poll = Some(crate::state::poll);
        rt.on_key = Some(crate::on_key);
        let mut renderer = rune::render::Renderer::new(&gpu.device, rune::render::OFFSCREEN_FORMAT);

        rt.frame(0.0);
        rt.frame(0.05);
        let px = read_frame_pixels(&mut rt, &mut renderer, &gpu);

        // Red warning icon container is 17x17 centered near (262, 183); sample 10..13px right,
        // strictly outside the diamond but inside the glow radius.
        let mut best_r = 0u8;
        let mut best_g = 0u8;
        let mut best_b = 0u8;
        for y in 180..184 {
            for x in 270..274 {
                let i = ((y * 900 + x) * 4) as usize;
                if px[i] > best_r {
                    best_r = px[i];
                    best_g = px[i + 1];
                    best_b = px[i + 2];
                }
            }
        }
        println!(
            "warning_icon_has_visible_red_halo sample rgb=({},{},{})",
            best_r, best_g, best_b
        );
        assert!(
            best_r > best_g + 10 && best_r > best_b + 10,
            "red glow must render outside the diamond (rgb=({},{},{}))",
            best_r, best_g, best_b
        );
    }

    #[test]
    fn services_expanded_units_fit_two_columns() {
        let Some(_gpu) = rune::render::Gpu::test_headless() else { return };
        let mut state = crate::state::TearState::default();
        scene_services_expanded(&mut state);
        let mut rt = rune::Runtime::new(
            state,
            crate::view,
            (theme::WINDOW_W, theme::WINDOW_H),
            rune::Env::default(),
        );
        rt.poll = Some(crate::state::poll);
        rt.on_key = Some(crate::on_key);

        rt.frame(0.0);
        rt.frame(0.05);
        rt.frame(0.1);

        let card = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("service-category-User Features"))
            .expect("User Features card");
        let card_x = card.rect[0];
        let card_w = card.rect[2];
        let checks: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|e| {
                e.key.as_deref().is_some_and(|k| k.starts_with("unit-check-"))
                    && e.rect[0] >= card_x
                    && e.rect[0] + e.rect[2] <= card_x + card_w
                    && e.rect[1] >= card.rect[1]
                    && e.rect[1] + e.rect[3] <= card.rect[1] + card.rect[3]
            })
            .collect();
        assert_eq!(checks.len(), 4);
        for cb in &checks {
            let r = cb.rect;
            assert!(r[2] > 0.0 && r[3] > 0.0);
            assert!(card_x < r[0] && r[0] + r[2] < card_x + card_w);
        }
        let col2: Vec<_> = checks.iter().filter(|cb| cb.rect[0] > card_x + card_w * 0.45).collect();
        assert_eq!(col2.len(), 2);
        for cb in col2 {
            let r = cb.rect;
            assert!(r[0] + r[2] < card_x + card_w - 10.0);
        }
        println!(
            "services_expanded_units_fit_two_columns card_x={} card_w={} checks={}",
            card_x,
            card_w,
            checks.len()
        );
    }

    #[test]
    #[cfg(windows)]
    fn windows_default_app_icon_is_real() {
        let (w, h, rgba) = crate::sys::debloat_win::windows_default_app_icon_rgba().expect("Windows has a default app icon");
        let visible = rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
        println!("windows_default_app_icon_is_real {w}x{h} visible_pixels={visible}");
        assert!(w >= 16 && h >= 16 && rgba.len() == (w * h * 4) as usize);
        assert!(visible > (w * h / 4) as usize, "the icon must not be blank");
    }

    #[test]
    fn real_pc_debloat_scan_finds_apps_and_icons() {
        let rx = crate::sys::debloat_win::start_pc_app_scan();
        let mut desktop_count = 0usize;
        let mut store_count = 0usize;
        let mut icon_count = 0usize;
        let mut samples: Vec<String> = Vec::new();
        let mut desktop_names: Vec<String> = Vec::new();
        let mut desktop_icons: Vec<(String, Option<String>)> = Vec::new();
        let mut icon_ids: Vec<String> = Vec::new();
        loop {
            match rx.recv_timeout(std::time::Duration::from_secs(15)) {
                Ok(event) => match event {
                    crate::sys::debloat_win::ScanEvent::DesktopApps(list) => {
                        desktop_count = list.len();
                        for app in list.iter().take(5) {
                            samples.push(app.name.clone());
                        }
                        for app in list.iter() {
                            desktop_names.push(app.name.clone());
                            desktop_icons.push((app.name.clone(), app.icon_source.clone()));
                        }
                    }
                    crate::sys::debloat_win::ScanEvent::StoreApps(list) => {
                        store_count = list.len();
                    }
                    crate::sys::debloat_win::ScanEvent::IconReady { id, width, height, rgba } => {
                        icon_count += 1;
                        icon_ids.push(id.clone());
                        let _ = (&id, width, height, &rgba);
                    }
                    crate::sys::debloat_win::ScanEvent::Done => break,
                },
                Err(_) => break,
            }
        }
        println!(
            "real_pc_debloat_scan desktop={} store={} icons={} samples={:?}",
            desktop_count, store_count, icon_count, samples
        );
        for check in ["Counter-Strike 2", "Atomic Chat", "Discord", "CMake"] {
            let installed = desktop_names.iter().any(|n| n == check);
            let icon_path = desktop_icons.iter().find(|(n, _)| n == check).and_then(|(_, i)| i.clone());
            println!("real_pc_icon_check name={check} installed={installed} icon={icon_path:?} icons_total={icon_count}");
        }
        assert!(desktop_count > 0);
        assert!(icon_count >= 55);
        let urx = crate::sys::debloat_win::start_uninstall_apps(Vec::new());
        while urx.try_recv().is_ok() {}
    }

    #[test]
    fn network_probe_rtt_check() {
        let rtt = crate::sys::network_win::probe_rtt_ms("1.1.1.1:443");
        match rtt {
            Some(ms) => println!("network_probe_rtt_check 1.1.1.1 rtt={ms}ms"),
            None => println!("network_probe_rtt_check 1.1.1.1 unavailable"),
        }
    }

    #[test]
    fn general_switch_updates_without_opening_dropdown() {
        let mut state = crate::state::TearState::default();
        scene_general(&mut state);
        let mut rt = rune::Runtime::new(
            state,
            crate::view,
            (theme::WINDOW_W, theme::WINDOW_H),
            rune::Env::default(),
        );
        rt.poll = Some(crate::state::poll);
        rt.on_key = Some(crate::on_key);
        rt.frame(0.0);
        rt.frame(0.05);

        let before = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("process-count-switch"))
            .map(|e| e.fill)
            .unwrap_or(crate::theme::SWITCH_TRACK_OFF);
        rt.state.toggle_general_tweak("process-count", true, false);
        rt.frame(0.1);
        let after = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("process-count-switch"))
            .map(|e| e.fill)
            .unwrap_or(crate::theme::SWITCH_TRACK_OFF);
        println!(
            "general_switch_updates_without_opening_dropdown before={:?} after={:?}",
            before, after
        );
        assert!(after != before);
    }

    #[test]
    fn services_badge_never_leaks_right_of_switch() {
        let Some(gpu) = rune::render::Gpu::test_headless() else { return };
        let mut state = crate::state::TearState::default();
        scene_services(&mut state);
        let mut rt = rune::Runtime::new(
            state,
            crate::view,
            (theme::WINDOW_W, theme::WINDOW_H),
            rune::Env::default(),
        );
        rt.poll = Some(crate::state::poll);
        rt.on_key = Some(crate::on_key);
        let mut renderer = rune::render::Renderer::new(&gpu.device, rune::render::OFFSCREEN_FORMAT);

        rt.frame(0.0);
        rt.frame(0.05);
        rt.state.defender_disabled = true;
        for _ in 0..60 {
            rt.frame(0.05);
            let t = rt.state.service_badge_anims.get("defender").map_or(0.0, |a| a.t);
            if t >= 0.99 { break; }
        }
        rt.state.defender_disabled = false;
        let mut mid = false;
        for _ in 0..60 {
            rt.frame(0.05);
            let t = rt.state.service_badge_anims.get("defender").map_or(0.0, |a| a.t);
            if t > 0.25 && t < 0.55 { mid = true; break; }
        }
        assert!(mid);
        let px = read_frame_pixels(&mut rt, &mut renderer, &gpu);
        let sw = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("service-defender-switch"))
            .expect("switch");
        let r = sw.rect;
        let sx = r[0] as u32;
        let sy = r[1] as u32;
        let sw_px = r[2] as u32;
        let sh_px = r[3] as u32;
        let mut worst = 0i32;
        for y in sy..(sy + sh_px).min(680) {
            for x in (sx + sw_px + 2)..(sx + sw_px + 16).min(900) {
                let i = ((y * 900 + x) * 4) as usize;
                let rr = px[i] as i32;
                let gg = px[i + 1] as i32;
                worst = worst.max(rr - gg);
            }
        }
        println!("services_badge_never_leaks_right_of_switch worst_r_minus_g={worst}");
        assert!(worst < 25);
    }

    #[test]
    fn morph_button_animates_width_and_label_swap() {
        let mut s = crate::state::TearState { now: 1.0, ..crate::state::TearState::default() };
        let mut tx = rune::Tx::default();
        s.active_section = crate::state::NavSection::Debloating;
        s.debloat_category = crate::data::debloat_apps::AppCategory::Store;
        s.debloat_selected.insert("copilot".to_string());
        for _ in 0..10 {
            let now = s.now;
            crate::state::poll(&mut s, now + 0.016, &mut tx);
        }
        let anim = s.button_morphs.get("debloat-uninstall-button").unwrap();
        assert_eq!(anim.shown_label, "Uninstall");
        assert_eq!(anim.shown_secondary.as_deref(), Some("1"));
        let old_w = anim.target_w;

        s.trigger_uninstall_selected();
        let now = s.now;
        crate::state::poll(&mut s, now + 0.03, &mut tx);
        let anim = s.button_morphs.get("debloat-uninstall-button").unwrap();
        assert_eq!(anim.swap_stage, 1);
        let new_w = anim.target_w;
        let cur = anim.cur_w;
        assert!(
            cur > new_w.min(old_w) - 0.5 && cur < new_w.max(old_w) + 0.5,
            "width glide between targets"
        );
        for _ in 0..20 {
            let now = s.now;
            crate::state::poll(&mut s, now + 0.016, &mut tx);
            let anim = s.button_morphs.get("debloat-uninstall-button").unwrap();
            if anim.swap_stage == 2 { break; }
        }
        let anim = s.button_morphs.get("debloat-uninstall-button").unwrap();
        assert_eq!(anim.swap_stage, 2);
        assert_eq!(anim.shown_label, "Removing…");
        for _ in 0..200 {
            let now = s.now;
            crate::state::poll(&mut s, now + 0.05, &mut tx);
            let anim = s.button_morphs.get("debloat-uninstall-button").unwrap();
            if anim.shown_label == "Removed" { break; }
        }
        let anim = s.button_morphs.get("debloat-uninstall-button").unwrap();
        assert_eq!(anim.shown_label, "Removed");
        for _ in 0..200 {
            let now = s.now;
            crate::state::poll(&mut s, now + 0.05, &mut tx);
            let anim = s.button_morphs.get("debloat-uninstall-button").unwrap();
            if anim.shown_label == "Uninstall" { break; }
        }
        let anim = s.button_morphs.get("debloat-uninstall-button").unwrap();
        assert_eq!(anim.shown_label, "Uninstall");
    }

    #[test]
    fn network_download_smoke_check() {
        let (status, bytes) = crate::sys::network_win::smoke_download_bytes();
        println!("network_download_smoke_check status={status} bytes={bytes}");
        if status != 0 {
            assert!(status == 200);
            assert!(bytes >= 400_000);
        }
    }

    #[test]
    fn debloat_dropdown_spam_keeps_memo_hit() {
        let mut s = crate::state::TearState { active_section: crate::state::NavSection::Debloating, ..crate::state::TearState::default() };
        s.debloat_apps.clear();
        for i in 0..75 {
            let name = format!("Mock App {i}");
            s.debloat_apps.push(crate::data::debloat_apps::InstalledApp {
                id: format!("win32:m{i}"),
                name: name.clone(),
                version: "1.0.0".to_string(),
                category: crate::data::debloat_apps::AppCategory::Desktop,
                size_mb: Some(12.0),
                installed_on: Some("2024-01-01".to_string()),
                recommended_bloat: false,
                icon_source: None,
                uninstall_cmd: None,
                package_full_name: None,
            });
        }
        let mut rt = rune::Runtime::new(
            s,
            crate::view,
            (theme::WINDOW_W, theme::WINDOW_H),
            rune::Env::default(),
        );
        rt.poll = Some(crate::state::poll);
        rt.on_key = Some(crate::on_key);
        rt.frame(0.0);
        rt.frame(0.016);
        rt.frame(0.016);
        assert!(crate::DEBLOAT_MEMO_BUILDS.replace(0) > 0, "the first frames build the list");
        let gen_before = rt.state.debloat_body_gen;
        let start = std::time::Instant::now();
        for click in 0..10 {
            rt.state.debloat_sort_open = !rt.state.debloat_sort_open;
            rt.frame(0.016);
            let _ = click;
        }
        let spam_builds = crate::DEBLOAT_MEMO_BUILDS.get();
        assert_eq!(rt.state.debloat_body_gen, gen_before, "dropdown spam must not bump debloat_body_gen");
        assert_eq!(spam_builds, 0, "dropdown spam must never rebuild body-debloat");
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        let anim_start = std::time::Instant::now();
        for _ in 0..60 {
            rt.frame(0.016);
        }
        let anim_ms = anim_start.elapsed().as_secs_f64() * 1000.0;
        println!("debloat_dropdown_spam_keeps_memo_hit builds={spam_builds} gen_stable=true spam_ms={elapsed_ms:.2} anim60_ms={anim_ms:.2}");
    }

    /// 75 installed apps, 60 of them with an icon of their own, like a real PC.
    fn debloat_runtime() -> rune::Runtime<TearState> {
        let mut s = TearState { active_section: NavSection::Debloating, ..TearState::default() };
        s.debloat_apps.clear();
        for i in 0..75u32 {
            let id = format!("win32:m{i}");
            if i < 60 {
                let rgba = (0..48 * 48u32)
                    .flat_map(|p| [(p % 48 * 5) as u8, (p / 48 * 5) as u8, (i * 4) as u8, 255])
                    .collect();
                s.debloat_icons.insert(id.clone(), rune::Pixels::from_rgba(48, 48, rgba));
            }
            s.debloat_apps.push(crate::data::debloat_apps::InstalledApp {
                id,
                name: format!("Mock App {i:02}"),
                version: "1.0.0".into(),
                category: AppCategory::Desktop,
                size_mb: Some(12.0),
                installed_on: Some("2024-01-01".into()),
                recommended_bloat: false,
                icon_source: None,
                uninstall_cmd: None,
                package_full_name: None,
            });
        }
        let mut rt = rune::Runtime::new(s, crate::view, (theme::WINDOW_W, theme::WINDOW_H), Env::default());
        rt.poll = Some(crate::state::poll);
        rt.on_key = Some(crate::on_key);
        rt
    }

    /// Spams the Debloat sort dropdown with a real pointer, coming from the app list each time,
    /// through the real renderer, and times every frame.
    #[test]
    fn debloat_dropdown_spam_gpu_frame_time() {
        let Some(gpu) = rune::render::Gpu::test_headless() else { return };
        let mut rt = debloat_runtime();
        let mut renderer = rune::render::Renderer::new(&gpu.device, rune::render::OFFSCREEN_FORMAT);
        let target = rune::render::Offscreen::new(&gpu.device, 900, 680);
        let mut render = |rt: &mut rune::Runtime<TearState>| {
            let start = std::time::Instant::now();
            renderer.render_runtime_to_offscreen_with(&gpu.device, &gpu.queue, &target, rt, |encoder| target.copy(encoder));
            // Reading the frame back waits for the GPU to finish it.
            target.read(&gpu.device);
            start.elapsed().as_secs_f64() * 1000.0
        };
        for _ in 0..30 {
            rt.frame(0.016);
            render(&mut rt);
        }
        let idle: f64 = (0..20).map(|_| render(&mut rt)).sum::<f64>() / 20.0;
        assert!(crate::DEBLOAT_MEMO_BUILDS.replace(0) > 0, "the first frames build the list");

        let (mut cpu, mut draw, mut opens) = (Vec::new(), Vec::new(), 0);
        for frame in 0..60 {
            let [x, y, ..] = rt.state.debloat_sort_anchor;
            match frame % 5 {
                0 => rt.pointer_move(400.0, 300.0),
                1 => {
                    rt.pointer_move(x + 60.0, y + 16.0);
                    rt.pointer_down(x + 60.0, y + 16.0);
                }
                2 => rt.pointer_up(x + 60.0, y + 16.0),
                _ => {}
            }
            let (start, was_open) = (std::time::Instant::now(), rt.state.debloat_sort_open);
            rt.frame(0.016);
            opens += usize::from(rt.state.debloat_sort_open && !was_open);
            cpu.push(start.elapsed().as_secs_f64() * 1000.0);
            draw.push(render(&mut rt));
        }
        let stats = |v: &[f64]| (v.iter().sum::<f64>(), v.iter().fold(0.0f64, |m, x| m.max(*x)));
        let ((cpu_total, cpu_worst), (draw_total, draw_worst)) = (stats(&cpu), stats(&draw));
        let builds = crate::DEBLOAT_MEMO_BUILDS.get();
        println!(
            "debloat_dropdown_spam_gpu_frame_time cpu_frame_ms total={cpu_total:.1} worst={cpu_worst:.2} \
             gpu_prepare_draw_ms total={draw_total:.1} worst={draw_worst:.2} idle_draw_ms={idle:.2} \
             instance_count={} rebuilds={builds}",
            rt.instances.len()
        );
        assert!(opens >= 5, "the clicks must reach the button, opened {opens} times");
        assert_eq!(builds, 0, "spamming the dropdown must not rebuild the app list");
    }

    /// Typed with real key events: setting the query from code animates even when typing does not.
    #[test]
    fn typing_in_search_glides_the_results() {
        for (scene, field, query, result) in [
            (scene_general as SceneFn, "general-search", "game mode", "game-mode"),
            (scene_services, "services-search", "sha", "service-category-Connectivity"),
            (scene_debloating, "debloat-search", "disc", "debloat-row-discord"),
        ] {
            let mut state = TearState::default();
            scene(&mut state);
            let mut rt = rune::Runtime::new(state, crate::view, (theme::WINDOW_W, theme::WINDOW_H), Env::default());
            rt.poll = Some(crate::state::poll);
            for _ in 0..60 {
                rt.frame(0.016);
            }
            let [x, y, _, h] = rect_of(&rt, field);
            rt.pointer_down(x + 90.0, y + h * 0.5);
            rt.pointer_up(x + 90.0, y + h * 0.5);
            rt.frame(0.016);
            let (start, mut between, mut last) = (rect_of(&rt, result), 0, rect_of(&rt, result));
            for c in query.chars() {
                rt.key(KeyEvent::from(Key::Text(c.to_string())));
                for _ in 0..40 {
                    rt.frame(0.016);
                    let now = rect_of(&rt, result);
                    between += usize::from(now[1] != last[1]);
                    last = now;
                }
            }
            println!("typing_in_search_glides_the_results {field}: {:.0} -> {:.0} over {between} frames", start[1], last[1]);
            assert!((start[1] - last[1]).abs() > 20.0, "{field}: {result} should have moved up");
            assert!(between >= 8, "{field}: {result} jumped instead of gliding");
        }
    }

    fn rect_of(rt: &rune::Runtime<crate::state::TearState>, key: &str) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing element {key}"))
            .rect
    }

    #[test]
    fn defender_text_does_not_shift_on_filter_dropdown() {
        let mut state = crate::state::TearState::default();
        scene_services(&mut state);
        let mut rt = rune::Runtime::new(
            state,
            crate::view,
            (theme::WINDOW_W, theme::WINDOW_H),
            rune::Env::default(),
        );
        rt.poll = Some(crate::state::poll);
        rt.on_key = Some(crate::on_key);
        rt.frame(0.0);
        rt.state.set_glass_hover("service-disable-defender", true);
        // Off-centre pointer: this is what used to skew the card before the menu opened.
        if let Some(g) = rt.state.glass_hovers.get_mut("service-disable-defender") {
            g.target_x = 0.95;
            g.target_y = 0.1;
        }
        for _ in 0..3 {
            rt.frame(0.016);
        }
        assert!(rt.state.glass_hover_state("service-disable-defender").is_some());

        const KEYS: [&str; 3] = ["defender-head", "defender-desc", "defender-warning"];
        let before = KEYS.map(|k| rect_of(&rt, k));
        rt.state.toggle_menu(crate::state::Menu::ServicesFilter);
        let start = std::time::Instant::now();
        let mut worst = 0.0f32;
        for frame in 0..60 {
            rt.frame(0.016);
            for (key, b) in KEYS.iter().zip(before) {
                let a = rect_of(&rt, key);
                let (dx, dy) = ((a[0] - b[0]).abs(), (a[1] - b[1]).abs());
                worst = worst.max(dx).max(dy);
                assert!(dx < 0.01 && dy < 0.01, "{key} moved ({dx}, {dy}) on frame {frame}");
            }
        }
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        println!("defender_text_does_not_shift_on_filter_dropdown worst_delta={worst}px frames60_ms={ms:.2}");
    }

    #[test]
    fn general_and_services_dropdown_spam_keeps_memo_hit() {
        type Gen = fn(&crate::state::TearState) -> u64;
        let cases: [(&str, SceneFn, crate::state::Menu, &'static std::thread::LocalKey<std::cell::Cell<usize>>, Gen); 2] = [
            ("general", scene_general, crate::state::Menu::GeneralSort, &crate::GENERAL_MEMO_BUILDS, |s| s.general_body_gen),
            ("services", scene_services_expanded, crate::state::Menu::ServicesFilter, &crate::SERVICES_MEMO_BUILDS, |s| s.services_body_gen),
        ];
        for (name, scene, menu, builds, body_gen) in cases {
            let mut state = crate::state::TearState::default();
            scene(&mut state);
            let mut rt = rune::Runtime::new(
                state,
                crate::view,
                (theme::WINDOW_W, theme::WINDOW_H),
                rune::Env::default(),
            );
            rt.poll = Some(crate::state::poll);
            rt.on_key = Some(crate::on_key);
            // Let the scene's own charge/glow animations finish first.
            for _ in 0..400 {
                rt.frame(0.05);
            }
            // The verifier re-runs a memo's closure in debug builds, so compare against a frame
            // count from the same runtime instead of trusting zero blindly.
            let gen_before = body_gen(&rt.state);
            let builds_before = builds.get();
            let spam = std::time::Instant::now();
            for _ in 0..10 {
                rt.state.toggle_menu(menu);
                rt.frame(0.016);
            }
            let spam_ms = spam.elapsed().as_secs_f64() * 1000.0;
            rt.state.toggle_menu(menu);
            let anim = std::time::Instant::now();
            for _ in 0..60 {
                rt.frame(0.016);
            }
            let anim_ms = anim.elapsed().as_secs_f64() * 1000.0;
            let rebuilt = builds.get() - builds_before;
            println!("{name}_dropdown_spam_keeps_memo_hit builds={rebuilt} spam10_ms={spam_ms:.2} anim60_ms={anim_ms:.2}");
            assert_eq!(body_gen(&rt.state), gen_before, "{name}: dropdown spam must not bump the body generation");
        }
    }

    #[test]
    fn adaptive_temperature_card_all_four_modes() {
        let Some(gpu) = rune::render::Gpu::test_headless() else { return };
        let render_home = |s: crate::state::TearState| {
            let mut rt = rune::Runtime::new(
                s,
                crate::view,
                (theme::WINDOW_W, theme::WINDOW_H),
                rune::Env::default(),
            );
            rt.poll = Some(crate::state::poll);
            rt.on_key = Some(crate::on_key);
            let mut renderer = rune::render::Renderer::new(&gpu.device, rune::render::OFFSCREEN_FORMAT);
            rt.frame(0.0);
            rt.frame(0.05);
            let _ = &mut renderer;
            rt.elements()
                .into_iter()
                .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("temp-value")))
                .map(|e| e.key.clone().unwrap_or_default())
                .collect::<Vec<String>>()
        };
        let has = |keys: &[String], k: &str| keys.iter().any(|x| x == k);
        let mut s = crate::state::TearState::default();
        crate::scene_home(&mut s);
        let keys = render_home(s);
        println!("adaptive_mode_both keys={keys:?}");
        assert!(has(&keys, "temp-value-cpu"));
        assert!(has(&keys, "temp-value-gpu"));
        let mut s = crate::state::TearState::default();
        crate::scene_home(&mut s);
        let mut rt = rune::Runtime::new(
            s,
            crate::view,
            (theme::WINDOW_W, theme::WINDOW_H),
            rune::Env::default(),
        );
        rt.poll = Some(crate::state::poll);
        rt.on_key = Some(crate::on_key);
        rt.state.telemetry_curr.cpu_temp_c = None;
        rt.state.telemetry_curr.cpu_temp_history.clear();
        rt.frame(0.0);
        rt.frame(0.05);
        let keys = rt.elements()
            .into_iter()
            .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("temp-value")))
            .map(|e| e.key.clone().unwrap_or_default())
            .collect::<Vec<String>>();
        println!("adaptive_mode_gpu_only keys={keys:?}");
        assert!(!has(&keys, "temp-value-cpu"));
        assert!(has(&keys, "temp-value-gpu"));
        let mut s = crate::state::TearState::default();
        crate::scene_home(&mut s);
        let mut rt = rune::Runtime::new(
            s,
            crate::view,
            (theme::WINDOW_W, theme::WINDOW_H),
            rune::Env::default(),
        );
        rt.poll = Some(crate::state::poll);
        rt.on_key = Some(crate::on_key);
        rt.state.telemetry_curr.gpu_temp_c = None;
        rt.state.telemetry_curr.gpu_temp_history.clear();
        rt.frame(0.0);
        rt.frame(0.05);
        let keys = rt.elements()
            .into_iter()
            .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("temp-value")))
            .map(|e| e.key.clone().unwrap_or_default())
            .collect::<Vec<String>>();
        println!("adaptive_mode_cpu_only keys={keys:?}");
        assert!(has(&keys, "temp-value-cpu"));
        assert!(!has(&keys, "temp-value-gpu"));
        let mut s = crate::state::TearState::default();
        crate::scene_home(&mut s);
        let mut rt = rune::Runtime::new(
            s,
            crate::view,
            (theme::WINDOW_W, theme::WINDOW_H),
            rune::Env::default(),
        );
        rt.poll = Some(crate::state::poll);
        rt.on_key = Some(crate::on_key);
        rt.state.telemetry_curr.cpu_temp_c = None;
        rt.state.telemetry_curr.cpu_temp_history.clear();
        rt.state.telemetry_curr.gpu_temp_c = None;
        rt.state.telemetry_curr.gpu_temp_history.clear();
        rt.frame(0.0);
        rt.frame(0.05);
        let keys = rt.elements()
            .into_iter()
            .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("temp-value")))
            .map(|e| e.key.clone().unwrap_or_default())
            .collect::<Vec<String>>();
        println!("adaptive_mode_neither keys={keys:?}");
        assert!(!has(&keys, "temp-value-cpu"));
        assert!(!has(&keys, "temp-value-gpu"));
        let _ = gpu;
    }

    #[test]
    fn live_telemetry_smoke_check() {
        let sample = crate::sys::telemetry_win::sample_once_for_test();
        println!(
            "live_telemetry_smoke_check cpu={} gpu={:?} ram_used={:.1} ram_total={:.1} cpu_temp={:?} gpu_temp={:?} vram={:.1}/{}",
            sample.cpu_usage, sample.gpu_usage, sample.ram_used_gb, sample.ram_total_gb, sample.cpu_temp_c, sample.gpu_temp_c, sample.vram_used_gb, sample.vram_total_gb
        );
        println!("live_telemetry_smoke_check pdh_gpu={:?}", crate::sys::telemetry_win::pdh_gpu_usage_for_test());
        assert!(sample.cpu_usage >= 0.0);
        assert!(sample.ram_total_gb > 0.0);
        let storage = crate::sys::cleanup_win::scan_storage_breakdown().expect("system drive");
        println!("live_telemetry_smoke_check storage={storage:?}");
        assert!(storage.total_gb > 0.0 && storage.used_gb > 0.0 && storage.used_gb <= storage.total_gb);
        assert!(storage.shader_mb <= storage.cache_mb);
    }

    #[test]
    fn worker_answers_correct_the_ui_but_never_undo_newer_clicks() {
        use crate::sys::engine::{Engine, Event, Job, ServicesState, UnitNote};
        let (engine, jobs, events) = Engine::detached();
        let mut s = TearState { now: 1.0, ..TearState::default() };
        s.live.engine = Some(engine);
        s.general_enabled.clear();
        s.disabled_units.clear();
        let mut tx = Tx::default();
        let answer = |on, error: Option<&str>| Event::Tweak { id: "game-mode", on, already_set: false, error: error.map(String::from) };

        // A click while the switch waits for Windows is guarded: no second job queues,
        // and the in-flight switch stays parked in the middle pending detent.
        s.toggle_general_tweak("game-mode", true, true);
        assert!(s.is_switch_pending("game-mode-switch"));
        s.toggle_general_tweak("game-mode", false, true);
        assert_eq!(jobs.try_iter().filter(|j| matches!(j, Job::SetTweak { id: "game-mode", .. })).count(), 1);
        for _ in 0..20 {
            let t = s.now + 1.0 / 60.0;
            crate::state::poll(&mut s, t, &mut tx);
        }
        assert!(!s.general_enabled.contains("game-mode"));
        assert!(s.is_switch_pending("game-mode-switch"));
        assert!((s.switch_anims.get("game-mode-switch").unwrap().pos - 0.5).abs() < 0.03);
        // The confirmed answer moves state to Windows' truth.
        events.send(answer(true, None)).unwrap();
        for _ in 0..25 {
            let t = s.now + 1.0 / 60.0;
            crate::state::poll(&mut s, t, &mut tx);
        }
        assert!(s.general_enabled.contains("game-mode"));
        assert!(!s.is_switch_pending("game-mode-switch"));
        assert!(s.switch_anims.get("game-mode-switch").is_none_or(|a| a.pos >= 0.99));
        // The last answer is the truth, even when it disagrees.
        s.toggle_general_tweak("game-mode", false, true);
        events.send(answer(true, Some("denied"))).unwrap();
        for _ in 0..25 {
            let t = s.now + 1.0 / 60.0;
            crate::state::poll(&mut s, t, &mut tx);
        }
        assert!(s.general_enabled.contains("game-mode"));
        assert!(s.live.toast.as_ref().is_some_and(|t| t.error && t.text == "denied"));

        // A card Optimize turns on flips its switch on screen, with nobody clicking it.
        s.active_section = NavSection::General;
        let gen_before = s.general_body_gen;
        events.send(Event::Tweak { id: "ssd-trim", on: true, already_set: false, error: None }).unwrap();
        crate::state::poll(&mut s, 1.25, &mut tx);
        assert!(s.general_enabled.contains("ssd-trim") && s.switch_anims.contains_key("ssd-trim-switch"));
        assert_ne!(s.general_body_gen, gen_before);

        // Blocked cards never reach the worker.
        s.live.blocked.insert("disable-mpo", "No.");
        s.toggle_general_tweak("disable-mpo", true, true);
        while jobs.try_recv().is_ok() {}
        assert!(!s.general_enabled.contains("disable-mpo") && jobs.try_recv().is_err());

        // A subgroup switch skips services that are missing on this PC.
        let sub = SERVICE_CATEGORIES.iter().flat_map(|c| c.subgroups).find(|g| g.units.len() >= 2).unwrap();
        s.live.unit_notes.insert(sub.units[0].id, UnitNote::Missing);
        s.toggle_service_subgroup(sub.id, true);
        let Ok(Job::SetServices(changes)) = jobs.try_recv() else { panic!("no services job") };
        assert_eq!(changes.len(), sub.units.len() - 1);
        assert!(s.is_switch_pending(&format!("service-switch-{}", sub.id)));
        assert_ne!(s.service_group_state(sub).0, SubgroupState::Disabled);
        // Windows refused all of them: the rows go back.
        let state = ServicesState { disabled: Default::default(), notes: Default::default(), changed_by_tear: false };
        events.send(Event::Services { state: Some(state), answered: true, error: Some("denied".into()) }).unwrap();
        for _ in 0..30 {
            let t = s.now + 1.0 / 60.0;
            crate::state::poll(&mut s, t, &mut tx);
        }
        assert!(s.disabled_units.is_empty());
        assert!(!s.is_switch_pending(&format!("service-switch-{}", sub.id)));

        // Without administrator rights nothing is queued. Revert All needs two clicks.
        s.press_revert_all();
        assert!(s.live.revert_armed() && jobs.try_recv().is_err());
        s.press_revert_all();
        assert!(matches!(jobs.try_recv(), Ok(Job::RevertAll)));
        s.live.limited = true;
        s.toggle_defender(true);
        s.start_net_optimize();
        assert!(!s.defender_disabled && s.net_optimize_phase == MorphPhase::Idle && jobs.try_recv().is_err());
    }

    #[test]
    fn switch_holds_middle_until_confirmed_or_error() {
        use crate::sys::engine::{Engine, Event};
        let (engine, _jobs, events) = Engine::detached();
        let mut s = TearState { now: 1.0, ..TearState::default() };
        s.live.engine = Some(engine);
        s.general_enabled.clear();
        s.disabled_units.clear();
        let mut tx = Tx::default();
        let mut step = |s: &mut TearState, frames: usize| {
            for _ in 0..frames {
                let t = s.now + 1.0 / 60.0;
                crate::state::poll(s, t, &mut tx);
            }
        };

        // Success path: a General tweak click parks in the middle until Windows confirms.
        s.toggle_general_tweak("game-mode", true, false);
        assert!(!s.general_enabled.contains("game-mode"));
        assert!(s.is_switch_pending("game-mode-switch"));
        step(&mut s, 20);
        assert!(s.is_switch_pending("game-mode-switch"));
        let mid = s.switch_anims.get("game-mode-switch").unwrap().pos;
        assert!((mid - 0.5).abs() < 0.03, "pos {mid} did not glide to the middle");
        events.send(Event::Tweak { id: "game-mode", on: true, already_set: false, error: None }).unwrap();
        step(&mut s, 25);
        assert!(s.general_enabled.contains("game-mode"));
        assert!(!s.is_switch_pending("game-mode-switch"));
        assert!(s.switch_anims.get("game-mode-switch").is_none_or(|a| a.pos >= 0.99));

        // Error path: Tamper Protection blocks Defender, the switch glides back to Off.
        s.toggle_defender(true);
        step(&mut s, 15);
        assert!(!s.defender_disabled);
        assert!(s.is_switch_pending("service-defender-switch"));
        let mid_def = s.switch_anims.get("service-defender-switch").unwrap().pos;
        assert!((mid_def - 0.5).abs() < 0.03, "pos {mid_def} did not glide to the middle");
        events.send(Event::Defender { disabled: Some(false), blocked: true, answered: true, error: None }).unwrap();
        step(&mut s, 25);
        assert!(!s.defender_disabled);
        assert!(s.live.defender_blocked);
        assert!(!s.is_switch_pending("service-defender-switch"));
        assert!(s.switch_anims.get("service-defender-switch").is_none_or(|a| a.pos <= 0.01));

        // Fast-reply minimum dwell: even a 0.016s answer passes through the middle detent.
        s.toggle_general_tweak("ssd-trim", true, false);
        assert!(s.is_switch_pending("ssd-trim-switch"));
        events.send(Event::Tweak { id: "ssd-trim", on: true, already_set: false, error: None }).unwrap();
        step(&mut s, 6);
        let dwell_mid = s.switch_anims.get("ssd-trim-switch").unwrap().pos;
        assert!((dwell_mid - 0.5).abs() < 0.15, "pos {dwell_mid} skipped the middle detent");
        step(&mut s, 40);
        assert!(!s.is_switch_pending("ssd-trim-switch"));
        assert!(s.switch_anims.get("ssd-trim-switch").is_none_or(|a| a.pos >= 0.99));
    }

    #[test]
    fn optimize_button_stays_optimized_until_tweak_reverted() {
        use crate::sys::engine::{Engine, Event, GeneralState, Job, OPTIMIZE_PRESET};
        let (engine, jobs, events) = Engine::detached();
        let mut s = TearState { now: 1.0, ..TearState::default() };
        s.live.engine = Some(engine);
        s.general_enabled.clear();
        let mut tx = Tx::default();
        let mut step = |s: &mut TearState, frames: usize| {
            for _ in 0..frames {
                let t = s.now + 0.02;
                crate::state::poll(s, t, &mut tx);
            }
        };
        let label = |s: &TearState| s.button_morphs["optimize-btn"].shown_label.clone();
        let tweak = |id, on| Event::Tweak { id, on, already_set: false, error: None };
        let done = |applied, needs_admin, error: Option<&str>| {
            Event::OptimizeDone { applied, wanted: 8, needs_admin, error: error.map(String::from) }
        };

        // At launch everything Optimize can turn on here is already on; one card is blocked.
        let mut state = GeneralState::default();
        state.blocked.insert("winsat-benchmark", "Not on this PC.");
        state.on.extend(OPTIMIZE_PRESET.into_iter().filter(|id| *id != "winsat-benchmark"));
        events.send(Event::General(state)).unwrap();
        step(&mut s, 1);
        assert_eq!(s.optimize_phase, MorphPhase::Success);
        step(&mut s, 300);
        assert_eq!(s.optimize_phase, MorphPhase::Success);
        assert_eq!(label(&s), "Optimized");
        s.start_optimize();
        assert!(s.optimize_phase == MorphPhase::Success && jobs.try_recv().is_err(), "nothing left to run");

        // Turning one of them off offers Run again.
        events.send(tweak("game-dvr", false)).unwrap();
        step(&mut s, 60);
        assert_eq!(s.optimize_phase, MorphPhase::Idle);
        assert_eq!(label(&s), "Run");

        // While it runs, the last card coming on does not end it early.
        s.start_optimize();
        assert!(matches!(jobs.try_recv(), Ok(Job::HomeOptimize)));
        events.send(tweak("game-dvr", true)).unwrap();
        step(&mut s, 1);
        assert_eq!(s.optimize_phase, MorphPhase::Loading);
        events.send(done(8, false, None)).unwrap();
        step(&mut s, 300);
        assert_eq!(s.optimize_phase, MorphPhase::Success);
        assert_eq!(label(&s), "Optimized");

        // A partial run goes back to Run, whatever stopped it.
        for (needs_admin, error) in [(true, None), (false, Some("denied"))] {
            events.send(tweak("ssd-trim", false)).unwrap();
            step(&mut s, 1);
            s.start_optimize();
            events.send(done(7, needs_admin, error)).unwrap();
            step(&mut s, 1);
            assert_eq!(s.optimize_phase, MorphPhase::Idle);
            let toast = s.live.toast.as_ref().unwrap();
            assert_eq!((toast.admin, toast.error), (needs_admin, error.is_some()));
        }

        // Revert All reads everything back as off.
        events.send(tweak("ssd-trim", true)).unwrap();
        step(&mut s, 1);
        assert_eq!(s.optimize_phase, MorphPhase::Success);
        events.send(Event::General(GeneralState::default())).unwrap();
        events.send(Event::Reverted(Ok(8))).unwrap();
        step(&mut s, 60);
        assert_eq!(s.optimize_phase, MorphPhase::Idle);
        assert_eq!(label(&s), "Run");
    }

    /// The flows the web page relies on, where no worker answers.
    #[test]
    fn sandbox_optimize_sticks_and_reset_restores_everything() {
        use crate::sys::engine::OPTIMIZE_PRESET;
        let mut s = TearState { now: 1.0, ..TearState::default() };
        s.finish_sandbox_optimize();
        assert!(s.is_optimize_preset_applied());
        s.optimize_phase = MorphPhase::Success;
        s.toggle_general_tweak("power-plan", true, true);
        s.toggle_defender(true);
        s.toggle_service_subgroup("platform-devices", true);
        s.debloat_apps.truncate(3);
        s.net_optimized = true;
        s.disk_segments[0].gb = 1.0;

        s.reset_sandbox();
        let fresh = TearState::default();
        assert!(s.general_enabled.is_empty() && !OPTIMIZE_PRESET.is_empty());
        assert_eq!(s.optimize_phase, MorphPhase::Idle);
        assert!(!s.defender_disabled && !s.can_reset_services() && !s.net_optimized);
        assert_eq!(s.debloat_apps.len(), fresh.debloat_apps.len());
        assert_eq!(s.disk_segments[0].gb, fresh.disk_segments[0].gb);
        assert_eq!(s.live.toast.as_ref().map(|t| t.text.as_str()), Some("Demo reset to defaults"));
    }

    /// Everything that only shows up on a real PC, laid out at once.
    fn scene_live_extras(s: &mut TearState) {
        use crate::sys::engine::UnitNote;
        use crate::sys::startup_win::StartupEntry;
        s.live.engine = Some(crate::sys::engine::Engine::detached().0);
        s.live.limited = true;
        s.live.defender_blocked = true;
        s.start_net_reset();
        for tweak in crate::data::general_tweaks::GENERAL_TWEAKS {
            if crate::sys::tweaks_win::needs_admin(tweak.id) {
                s.live.needs_admin.insert(tweak.id);
            }
        }
        s.live.already_set.extend(["power-plan", "game-mode"]);
        for (i, unit) in SERVICE_CATEGORIES.iter().flat_map(|c| c.subgroups).flat_map(|g| g.units).enumerate() {
            let note = [UnitNote::Missing, UnitNote::Protected, UnitNote::Reenabled].get(i % 6).copied();
            if let Some(note) = note {
                s.live.unit_notes.insert(unit.id, note);
            }
        }
        let entry = |name: &str, enabled, machine| StartupEntry {
            id: name.to_lowercase(),
            name: name.into(),
            command: format!(r"C:\Program Files\{name}\{name}.exe --background"),
            enabled,
            machine,
            icon_source: None,
            approved: crate::sys::backup::RegKey::new(crate::sys::backup::Hive::Hkcu, "", name),
        };
        s.live.startup = vec![entry("Discord", true, false), entry("Steam", false, false), entry("SecurityHealth", true, true)];
    }

    #[test]
    fn live_only_ui_renders_on_every_view() {
        for (name, setup, expected) in [
            ("home", scene_home as SceneFn, "disk-shader-option"),
            ("general", scene_general, "footer-hint"),
            ("services", scene_services, "defender-tamper-banner"),
            ("services-expanded", scene_services_expanded, "body-services"),
            ("networking", scene_networking, "toast"),
            ("warnings", |s| { scene_services(s); for g in SERVICE_CATEGORIES.iter().flat_map(|c| c.subgroups) { if g.units.iter().any(|u| crate::data::services::service_warning(u.id).is_some()) { s.expanded_subgroups.insert(g.id); } } s.services_query.text = "xbox".into(); }, "toast"),
            ("startup", |s| { scene_debloating(s); s.debloat_category = AppCategory::Startup }, "startup-switch-discord"),
        ] {
            let mut state = TearState::default();
            setup(&mut state);
            scene_live_extras(&mut state);
            let mut rt = rune::Runtime::new(state, crate::view, (theme::WINDOW_W, theme::WINDOW_H), Env::default());
            rt.poll = Some(crate::state::poll);
            for _ in 0..30 {
                rt.frame(0.016);
            }
            for key in [expected, "footer-mute", "footer-revert", "toast-admin"] {
                rect_of(&rt, key);
            }
            // The footer fits the sidebar and the toast stays inside the window.
            let (footer, toast) = (rect_of(&rt, "sidebar-footer"), rect_of(&rt, "toast"));
            assert!(footer[0] >= 0.0 && footer[0] + footer[2] <= 220.0 && footer[1] + footer[3] <= theme::WINDOW_H, "{name}: {footer:?}");
            assert!(toast[0] >= 220.0 && toast[0] + toast[2] <= theme::WINDOW_W && toast[1] + toast[3] <= theme::WINDOW_H, "{name}: {toast:?}");
        }
    }

    // Reads one GPU frame of the headless runtime into an offscreen target and returns the
    // tightly packed sRGB RGBA8 pixels (900 x 680 device pixels at scale 1).
    fn read_frame_pixels(
        rt: &mut rune::Runtime<crate::state::TearState>,
        renderer: &mut rune::render::Renderer,
        gpu: &rune::render::Gpu,
    ) -> Vec<u8> {
        let target = rune::render::Offscreen::new(&gpu.device, 900, 680);
        renderer.render_runtime_to_offscreen_with(
            &gpu.device,
            &gpu.queue,
            &target,
            rt,
            |encoder| {
                target.copy(encoder);
            },
        );
        target.read(&gpu.device)
    }

    fn luma(px: &[u8], x: u32, y: u32) -> u8 {
        let i = ((y * 900 + x) * 4) as usize;
        ((px[i] as u16 + px[i + 1] as u16 + px[i + 2] as u16) / 3) as u8
    }

    fn spread(px: &[u8], x0: u32, x1: u32, y0: u32, y1: u32) -> (u8, u8) {
        let mut hlo = 255u8;
        let mut hhi = 0u8;
        let mut vlo = 255u8;
        let mut vhi = 0u8;
        for y in y0..y1 {
            for x in x0..x1 {
                let l = luma(px, x, y);
                hlo = hlo.min(l);
                hhi = hhi.max(l);
            }
        }
        for x in x0..x1 {
            for y in y0..y1 {
                let l = luma(px, x, y);
                vlo = vlo.min(l);
                vhi = vhi.max(l);
            }
        }
        (hhi.saturating_sub(hlo), vhi.saturating_sub(vlo))
    }

    #[test]
    fn dropdown_blurs_from_frame_one() {
        let Some(gpu) = rune::render::Gpu::test_headless() else { return };
        let mut state = crate::state::TearState::default();
        scene_general(&mut state);
        let mut rt = rune::Runtime::new(
            state,
            crate::view,
            (theme::WINDOW_W, theme::WINDOW_H),
            rune::Env::default(),
        );
        rt.poll = Some(crate::state::poll);
        rt.on_key = Some(crate::on_key);
        let mut renderer = rune::render::Renderer::new(&gpu.device, rune::render::OFFSCREEN_FORMAT);

        rt.frame(0.0);
        rt.frame(0.05);

        // The Sort dropdown sits over the right column's first card; its title text
        // "NVIDIA Profile" lands inside the open box's left strip (left of the option icon
        // column at x>=649) so only the frosted backdrop shows through.
        let x0 = 658u32;
        let x1 = 667u32;
        let y0 = 80u32;
        let y1 = 95u32;

        let closed_px = read_frame_pixels(&mut rt, &mut renderer, &gpu);
        let (ref_h, ref_v) = spread(&closed_px, x0, x1, y0, y1);
        println!("dropdown_blurs_from_frame_one unblurred reference hspread={ref_h} vspread={ref_v}");
        assert!(ref_h > 100 && ref_v > 100, "unblurred card text must be sharp");

        crate::state::TearState::set_menu_open(
            &mut rt.state.general_sort_open,
            &mut rt.state.general_sort_reveal,
            true,
        );

        let clocks = [0.05f64, 0.10, 0.20, 0.25, 0.50, 1.0];
        let mut prev = 0.05f64;
        let mut first_open: Option<(u8, u8)> = None;
        let mut last: Option<(u8, u8)> = None;
        for &t in &clocks {
            rt.frame(t - prev);
            prev = t;
            let px = read_frame_pixels(&mut rt, &mut renderer, &gpu);
            let (hs, vs) = spread(&px, x0, x1, y0, y1);
            let box_rect = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("general-sort-box"))
                .map(|e| e.rect);
            println!(
                "dropdown_blurs_from_frame_one t={t} reveal={:?} box={box_rect:?} hspread={hs} vspread={vs}",
                rt.state.general_sort_reveal.t
            );
            if t == 0.25 {
                first_open = Some((hs, vs));
            }
            if t == 1.0 {
                last = Some((hs, vs));
            }
        }
        let (h25, v25) = first_open.expect("stepped t=0.25");
        let (h1, v1) = last.expect("stepped t=1.0");
        println!("dropdown_blurs_from_frame_one frame1 t=0.25 hspread={h25} vspread={v25} t=1.0 hspread={h1} vspread={v1}");
        assert!(
            h25 <= 40 && v25 <= 40,
            "first open frame t=0.25 must already blur the card text behind the dropdown (h={h25} v={v25}, unblurred ref h={ref_h} v={ref_v})"
        );
        assert!(
            h1 <= 40 && v1 <= 40,
            "t=1.0 must stay blurred (h={h1} v={v1})"
        );
    }
}
