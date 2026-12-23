//! 220px frosted-glass Tear sidebar (`SystemMaterial::Glass` over `#070707 @ 45%`)
//! with top-anchored navigation (`pt(10) px(10)`), spring-animated sliding active
//! highlight, and draggable empty chrome matching `SidebarNav.tsx` 1:1.

#[cfg(windows)]
use rune::SystemMaterial;
use rune::{Color, Cursor, Easing, El, PointerEvent, Shape, Tx, col, el, row, text};

use crate::icons;
use crate::state::{NavSection, TearState};
use crate::sys::audio::SoundCue;
use crate::ui::glass_rim_overlay;
use crate::theme;

const ITEM_H: f32 = 34.0;
const ITEM_GAP: f32 = 3.0;

fn sidebar_indicator_transform(
    s: &TearState,
    target_y: f32,
    item_step: f32,
) -> (f32, f32, f32) {
    let ease_out = Easing::cubic(0.22, 1.0, 0.36, 1.0);
    let overshoot = Easing::cubic(0.24, 1.16, 0.36, 1.0);

    if let Some(started) = s.sidebar_tap_started_at {
        let elapsed = if started < 0.0 { 0.0 } else { (s.now - started) as f32 };
        let x = (elapsed / 0.32).clamp(0.0, 1.0);
        let u = ease_out.eval(x);
        let (sx, sy) = keyframe2(
            u,
            &[(0.0, (1.0, 1.0)), (0.28, (0.965, 0.9)), (0.64, (1.018, 1.045)), (1.0, (1.0, 1.0))],
        );
        return (target_y, sx, sy);
    }

    if let Some(started) = s.sidebar_travel_started_at {
        let prev_index = s.sidebar_travel_prev_index as f32;
        let steps = (s.active_section.index() as f32 - prev_index).abs();
        let duration = 0.44f32.min(0.29 + steps * 0.035);
        let stretch_y = 1.16f32.min(1.04 + steps * 0.03);
        let elapsed = if started < 0.0 { 0.0 } else { (s.now - started) as f32 };
        let x = (elapsed / duration).clamp(0.0, 1.0);
        let v = overshoot.eval(x);
        let prev_y = prev_index * item_step;
        let y = prev_y + (target_y - prev_y) * v;
        let morph_duration = (duration * 1000.0).max(300.0) / 1000.0;
        let _ = morph_duration;
        let u_morph = (elapsed / morph_duration).clamp(0.0, 1.0);
        let u_morph = ease_out.eval(u_morph);
        let (sx, sy) = keyframe2(
            u_morph,
            &[
                (0.0, (1.0, 1.0)),
                (0.38, (0.98, stretch_y)),
                (0.72, (1.012, 0.975)),
                (1.0, (1.0, 1.0)),
            ],
        );
        return (y, sx, sy);
    }

    (target_y, 1.0, 1.0)
}

fn keyframe2(u: f32, frames: &[(f32, (f32, f32))]) -> (f32, f32) {
    for pair in frames.windows(2) {
        let (t0, v0) = pair[0];
        let (t1, v1) = pair[1];
        if u >= t0 && u <= t1 {
            let local = if t1 == t0 { 0.0 } else { (u - t0) / (t1 - t0) };
            let sx = v0.0 + (v1.0 - v0.0) * local;
            let sy = v0.1 + (v1.1 - v0.1) * local;
            return (sx, sy);
        }
    }
    let (_, last) = frames[frames.len() - 1];
    last
}

pub fn sidebar(s: &TearState) -> El {
    let active_idx = s.active_section.index() as f32;
    let item_step = ITEM_H + ITEM_GAP;
    let target_y = active_idx * item_step;
    let (indicator_y, pill_sx, pill_sy) = sidebar_indicator_transform(s, target_y, item_step);

    let indicator = el()
        .key("sidebar-indicator")
        .absolute(0.0, indicator_y)
        .w_full()
        .h(ITEM_H)
        .radius(7.0)
        .fill(Color::WHITE.alpha(0.09))
        .border(1.0, Color::WHITE.alpha(0.07))
        .scale_xy(pill_sx, pill_sy)
        .a11y_hidden();

    let mut items = col().key("sidebar-list").w_full().gap(ITEM_GAP);
    for section in NavSection::ALL {
        let active = s.active_section == section;
        let nav_key_h = format!("nav-{}", section.key());
        let hover_t = s.glass_hovers.get(&nav_key_h).map_or(0.0, |g| g.intensity);
        let lerp_u8 = |from: u8, to: u8, t: f32| -> u8 {
            ((from as f32 + (to as f32 - from as f32) * t).clamp(0.0, 255.0)).round() as u8
        };
        let icon_color = if active {
            Color::srgb(0xF2F2F2)
        } else {
            Color::srgb_u8(
                lerp_u8(0x73, 0xBD, hover_t),
                lerp_u8(0x73, 0xBD, hover_t),
                lerp_u8(0x73, 0xBD, hover_t),
            )
        };
        let label_color = if active {
            Color::srgb(0xF2F2F2)
        } else {
            Color::srgb_u8(
                lerp_u8(0x8F, 0xD4, hover_t),
                lerp_u8(0x8F, 0xD4, hover_t),
                lerp_u8(0x8F, 0xD4, hover_t),
            )
        };

        let glyph = match section {
            NavSection::Home => icons::home(icon_color),
            NavSection::General => icons::sliders(icon_color),
            NavSection::Debloating => icons::package_minus(icon_color),
            NavSection::Networking => icons::globe(icon_color, 1.5),
            NavSection::Services => icons::server(icon_color),
        };

        items = items.child({
            let nav_key = format!("nav-{}", section.key());
            let hover_t = s.glass_hovers.get(&nav_key).map_or(0.0, |g| g.intensity);
            let center_nudge = hover_t * 14.0;

            let inner = row()
                .gap(10.0)
                .center_y()
                .transform_matrix([1.0, 0.0, 0.0, 1.0, center_nudge, 0.0])
                .child(icons::icon_el(glyph, 16.0))
                .child(
                    text(section.label())
                        .key("label")
                        .font(theme::FONT_NAV)
                        .color(label_color)
                        .a11y_hidden(),
                );

            let mut nav_row = row()
                .key(nav_key.clone())
                .role("tab")
                .label(section.label())
                .checked(active)
                .focusable(true)
                .cursor(Cursor::Pointer)
                .w_full()
                .h(ITEM_H)
                .px(11.0)
                .center_y()
                .radius(7.0)
                .hover_fill(if active {
                    Color::TRANSPARENT
                } else {
                    Color::WHITE.alpha(0.045)
                })
                .press_fill(if active {
                    Color::WHITE.alpha(0.07)
                } else {
                    Color::TRANSPARENT
                })
                .press_scale(0.985)
                .no_window_drag()
                .on_layout({
                    let k = nav_key.clone();
                    move |st: &mut TearState, r: [f32; 4]| st.set_glass_rect(&k, r)
                })
                .on_hover_change({
                    let k = nav_key.clone();
                    move |st: &mut TearState, hovered: bool, _| {
                        st.hovered_nav = if hovered { Some(section) } else { None };
                        st.set_glass_hover(&k, hovered);
                    }
                })
                .on_pointer_move_local({
                    let k = nav_key.clone();
                    move |st: &mut TearState, p: PointerEvent, _tx: &mut Tx| {
                        st.set_glass_pointer_event(&k, p)
                    }
                })
                .on_press(move |st: &mut TearState| {
                    if section == st.active_section {
                        st.start_sidebar_tap();
                    } else {
                        let prev = st.active_section;
                        st.navigate(section);
                        st.start_sidebar_travel(prev);
                        st.play_sound(SoundCue::TabSwitch);
                    }
                });
            if let Some(rim) = glass_rim_overlay(s, &nav_key, 7.0) {
                nav_row = nav_row.child(rim);
            }
            nav_row.child(inner)
        });
    }

    let nav_group = el()
        .key("sidebar-nav")
        .w_full()
        .child(indicator)
        .child(items);

    // Windows blurs the desktop behind the sidebar; on the website the page does it.
    #[cfg(windows)]
    let glass = col().system_material(SystemMaterial::Glass).fill(theme::BG_SIDEBAR_TINT);
    #[cfg(not(windows))]
    let glass = col().fill(theme::BG_SIDEBAR_TINT.alpha(0.3));

    glass
        .key("sidebar")
        .w(theme::SIDEBAR_W)
        .h_full()
        .shrink_by(0.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], theme::BORDER_SIDEBAR_DIV)
        .window_drag()
        .px(10.0)
        .pt(10.0)
        .pb(12.0)
        .child(nav_group)
        .child(
            el().key("sidebar-drag-spacer")
                .w_full()
                .grow(1.0)
                .window_drag(),
        )
        .child(footer(s))
}

/// Two quiet icons: mute, and undo everything (which asks for a second click).
fn footer(s: &TearState) -> El {
    let sound_on = s.live.settings.sound_enabled;
    let undo = if s.live.revert_armed() {
        theme::ACCENT_RED_SOFT
    } else {
        Color::WHITE.alpha(if s.live.busy_reverting { 0.16 } else { 0.38 })
    };
    row()
        .key("sidebar-footer")
        .w_full()
        .shrink_by(0.0)
        .px(3.0)
        .gap(2.0)
        .child(footer_icon(
            "footer-mute",
            if sound_on { "Mute sounds" } else { "Unmute sounds" },
            icons::speaker(Color::WHITE.alpha(0.38), !sound_on),
            TearState::toggle_sound,
        ))
        .child(footer_icon(
            "footer-revert",
            "Undo everything Tear changed",
            icons::rotate_ccw(undo),
            TearState::press_revert_all,
        ))
}

fn footer_icon(key: &'static str, label: &str, icon: Shape, on_press: fn(&mut TearState)) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .size(30.0, 30.0)
        .shrink_by(0.0)
        .center()
        .radius(7.0)
        .hover_fill(Color::WHITE.alpha(0.05))
        .press_scale(0.94)
        .no_window_drag()
        .on_press(move |st: &mut TearState| {
            st.play_sound(SoundCue::ButtonPress);
            on_press(st);
        })
        .child(icons::icon_el(icon, 15.0))
}
