//! Shared Tear UI primitives: crystal-glass cards, tactile graphite switches,
//! frosted checkboxes, frosted morphing status buttons with GPU spinner arcs,
//! frosted search bars, and custom 46px Windows caption buttons.

use std::f32::consts::PI;

use rune::{
    BackdropBlur, Color, Cursor, El, PointerEvent, Shadow, Shape, TextEdit, Transition, Tx, col, el, row,
    text, text_input,
};

use crate::icons;
use crate::shaders::{
    AmbientTone, ambient_button_shader, liquid_glass_hover_shader, spinner_arc_shader,
};
use crate::state::TearState;
use crate::sys::audio::SoundCue;
use crate::theme;

/// Tear crystal-glass v2 surface (`tear-glass-v2`), exact 138deg translucent sheen,
/// bottom inset hairline, hover border lift, and zero top white glow.
///
/// STEP4: cursor-tracking Apple Liquid Glass hover rim. `on_layout` / `on_hover_change` /
/// `on_pointer_move_local` are passive observers (no native overlay input region, never takes
/// presses or hover from children), so switches and buttons inside the card keep working.
pub fn tear_card(s: &TearState, key: impl Into<String>) -> El {
    let key_str = key.into();
    let mut card = col()
        .key(key_str.clone())
        .radius(theme::CARD_RADIUS)
        .linear_gradient(theme::CARD_GRADIENT_ANGLE, theme::CARD_GRADIENT_STOPS)
        .border(1.0, theme::BORDER_CARD)
        .hover_border(theme::BORDER_CARD_HOVER)
        .box_shadow(theme::CARD_INSET_BOTTOM_SHADOW)
        .clip_rounded(theme::CARD_RADIUS)
        .on_layout({
            let k = key_str.clone();
            move |st: &mut TearState, r: [f32; 4]| st.set_glass_rect(&k, r)
        })
        .on_hover_change({
            let k = key_str.clone();
            move |st: &mut TearState, inside: bool, _tx: &mut Tx| st.set_glass_hover(&k, inside)
        })
        .on_pointer_move_local({
            let k = key_str.clone();
            move |st: &mut TearState, p: PointerEvent, _tx: &mut Tx| {
                st.set_glass_pointer_event(&k, p)
            }
        });

    // Wide or tall cards never take the 3D hover transform: it snaps when it is dropped, and
    // it promotes a large surface to its own layer.
    let tall_card = key_str == "debloat-table"
        || key_str.starts_with("service-category-")
        || key_str == "service-disable-defender"
        || key_str == "temperature-monitor";
    let skip_shader = key_str == "debloat-table";
    let popup_open = s.any_popup_open();
    let hover = s.glass_hover_state(&key_str);

    card = match hover {
        Some((_, _, gi, dx, dy)) if !tall_card && !popup_open => card
            .transform_matrix([1.0, 0.0, 0.0, 1.0, dx * 2.2, dy * 1.8])
            .scale_xy(1.0 + 0.007 * gi, 1.0 + 0.007 * gi)
            .rotate_y(dx * 0.022)
            .rotate_x(-dy * 0.022)
            .perspective(900.0)
            .box_shadow(Shadow {
                x: -dx * 5.0,
                y: 12.0 + 3.0 * gi - dy * 3.5,
                blur: 30.0 + 8.0 * gi,
                spread: 0.0,
                color: Color::BLACK.alpha(0.48 + 0.12 * gi),
                inset: false,
            }),
        _ => card.box_shadow(theme::CARD_SHADOW),
    };

    // Permanent slot at child index 0, so caller children never change position (and never
    // play an enter/exit transition) when the hover rim comes and goes.
    let mut fx_slot = el()
        .key("card-fx-slot")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .a11y_hidden();
    if let Some((gx, gy, gi, _, _)) = hover
        && !skip_shader
        && (!popup_open || tall_card)
    {
        fx_slot = fx_slot.child(
            el().key("liquid-glass-hover")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .shader(liquid_glass_hover_shader(gx, gy, gi, theme::CARD_RADIUS))
                .a11y_hidden(),
        );
    }

    card.child(fx_slot)
}

pub trait GlassTrackingExt {
    fn attach_glass_tracking(self, key: &str) -> Self;
}

impl GlassTrackingExt for El {
    fn attach_glass_tracking(self, key: &str) -> Self {
        attach_glass_tracking_free(self, key)
    }
}

fn attach_glass_tracking_free(el: El, key: &str) -> El {
    let k = key.to_string();
    el.on_layout({
        let k = k.clone();
        move |st: &mut TearState, r: [f32; 4]| st.set_glass_rect(&k, r)
    })
    .on_hover_change({
        let k = k.clone();
        move |st: &mut TearState, inside: bool, _tx: &mut Tx| st.set_glass_hover(&k, inside)
    })
    .on_pointer_move_local({
        let k = k.clone();
        move |st: &mut TearState, p: PointerEvent, _tx: &mut Tx| {
            st.set_glass_pointer_event(&k, p)
        }
    })
}

/// Crisp inset horizontal hairline divider matching Tear's featured cards
/// (floating cleanly inside the container edges with softly feathered ends).
pub fn inset_divider(inset_x: f32, alpha: f32) -> El {
    el().w_full()
        .h(1.0)
        .shrink_by(0.0)
        .px(inset_x)
        .child(
            el().w_full()
                .h(1.0)
                .linear_gradient(
                    std::f32::consts::FRAC_PI_2,
                    [
                        (0.0, Color::WHITE.alpha(alpha * 0.25)),
                        (0.10, Color::WHITE.alpha(alpha)),
                        (0.90, Color::WHITE.alpha(alpha)),
                        (1.0, Color::WHITE.alpha(alpha * 0.25)),
                    ],
                ),
        )
}

pub fn glass_hover_rim(s: &TearState, key: &str) -> Option<(f32, f32, f32)> {
    s.glass_hover_state(key)
        .map(|(gx, gy, gi, _dx, _dy)| (gx, gy, gi))
}

pub fn glass_rim_overlay(s: &TearState, key: &str, radius: f32) -> Option<El> {
    s.glass_hover_state(key).map(|(gx, gy, gi, _dx, _dy)| {
        el()
            .key("liquid-glass-hover")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .shader(liquid_glass_hover_shader(gx, gy, gi, radius))
            .a11y_hidden()
    })
}

/// Tear tactile graphite frosted-smoke toggle switch (`40 x 22`, `18 x 18` knob,
/// gliding inner ambient cool-blue radial wash). OFF<->ON transitions ride a smooth
/// critically-damped spring through the middle pending detent (`0.5`) whenever live
/// mode waits for Windows, with the cool-blue left inner edge sliver preserved while OFF.
pub fn tear_switch(
    s: &TearState,
    key: impl Into<String>,
    checked: bool,
    aria_label: impl Into<String>,
    on_toggle: impl Fn(&mut TearState, bool, &mut Tx) + 'static,
) -> El {
    let (w, h, knob) = (40.0, 22.0, 18.0);
    let inset = (h - knob) * 0.5; // 2.0px
    let key_str = key.into();
    let base_d = knob;
    let x_off = 2.0;
    let x_on = 20.0;
    let (t, is_pending) = s.switch_visual_state(&key_str, checked);
    let mid_factor = if is_pending { (1.0 - (t - 0.5).abs() * 2.0).clamp(0.0, 1.0) } else { 0.0 };
    let thumb_w = base_d + 3.0 * mid_factor;
    let center_x = (x_off + base_d * 0.5) + ((x_on + base_d * 0.5) - (x_off + base_d * 0.5)) * t;
    let thumb_x = center_x - thumb_w * 0.5;
    let pulse = 0.80 + 0.14 * ((s.now as f32) * 6.5).sin();

    let track_off = crate::theme::SWITCH_TRACK_OFF;
    let track_on = crate::theme::SWITCH_TRACK_ON;
    let mut track = crate::state::mix_oklab(track_off, track_on, t);
    if is_pending {
        track = crate::state::mix_oklab(track, track_off, 0.2 * mid_factor);
    }
    let track_hover = crate::state::mix_oklab(crate::theme::SWITCH_TRACK_OFF_HOVER, crate::theme::SWITCH_TRACK_ON_HOVER, t);
    let border_a = 0.10 + (0.19 - 0.10) * t;
    let hover_border_a = 0.17 + (0.28 - 0.17) * t;
    let sliver_a = 0.15 * (1.0 - t);
    let wash_x = -12.0 + (8.0 - (-12.0)) * t;
    let wash_opacity = 0.11 + (0.35 - 0.11) * t;
    let knob_fill = crate::state::mix_oklab(crate::theme::SWITCH_KNOB_OFF, crate::theme::SWITCH_KNOB_ON, t);
    let knob_fill = if is_pending {
        Color {
            r: knob_fill.r * pulse,
            g: knob_fill.g * pulse,
            b: knob_fill.b * pulse,
            a: knob_fill.a,
        }
    } else {
        knob_fill
    };

    let mut sw = el().key(key_str.clone())
        .role("switch")
        .label(aria_label.into())
        .checked(checked)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .size(w, h)
        .shrink_by(0.0)
        .radius(h * 0.5)
        .clip_rounded(h * 0.5)
        .fill(track)
        .hover_fill(track_hover)
        .border(1.0, Color::WHITE.alpha(border_a))
        .hover_border(Color::WHITE.alpha(hover_border_a))
        .attach_glass_tracking(&key_str)
        .box_shadow(Shadow {
            x: 1.5,
            y: 0.0,
            blur: 4.0,
            spread: 0.0,
            color: Color::srgb(0x93C5FD).alpha(sliver_a),
            inset: true,
        })
        .on_press({
            let press_key = key_str.clone();
            move |st: &mut TearState, tx: &mut Tx| {
                if st.is_switch_pending(&press_key) {
                    return;
                }
                on_toggle(st, !checked, tx);
            }
        });
    if let Some(rim) = glass_rim_overlay(s, &key_str, 11.0) {
        sw = sw.child(rim);
    }
    sw
        .child(
            // Clipped strictly inside the 1px rim so the ambient wash never bleeds onto the border
            el().key("wash-clip")
                .pin(Some(1.0), Some(1.0), Some(1.0), Some(1.0))
                .radius(10.0)
                .clip_rounded(10.0)
                .child(
                    el().key("ambient-wash")
                        .size(38.0, 26.0)
                        .absolute(wash_x, -3.0)
                        .opacity(wash_opacity)
                        .radial_gradient(
                            [0.5, 0.5],
                            0.5,
                            [
                                (0.0, Color::srgba_u8(96, 165, 250, 122)),
                                (0.45, Color::srgba_u8(59, 130, 246, 51)),
                                (1.0, Color::TRANSPARENT),
                            ],
                        ),
                ),
        )
        .child(
            el().key("knob")
                .size(thumb_w, base_d)
                .absolute(thumb_x, inset)
                .radius(thumb_w * 0.5)
                .fill(knob_fill)
                .shadow(1.0, 3.0, Color::BLACK.alpha(0.45)),
        )
}

/// Translucent frosted-glass `16 x 16` checkbox matching Debloat & Services views.
pub fn tear_checkbox(
    key: impl Into<String>,
    checked: bool,
    indeterminate: bool,
    aria_label: impl Into<String>,
    on_press: impl Fn(&mut TearState, &mut Tx) + 'static,
) -> El {
    let active = checked || indeterminate;
    let mut box_el = el()
        .key(key.into())
        .role("checkbox")
        .label(aria_label.into())
        .checked(checked)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .size(16.0, 16.0)
        .shrink_by(0.0)
        .center()
        .radius(5.0)
        .press_scale(0.90)
        .on_press(on_press);

    if active {
        box_el = box_el
            .linear_gradient(
                theme::CARD_GRADIENT_ANGLE,
                [
                    (0.0, Color::WHITE.alpha(0.28)),
                    (0.5, Color::WHITE.alpha(0.13)),
                    (1.0, Color::WHITE.alpha(0.06)),
                ],
            )
            .border(1.0, Color::WHITE.alpha(0.28))
            .shadow(2.0, 8.0, Color::BLACK.alpha(0.45));
    } else {
        box_el = box_el
            .linear_gradient(
                theme::CARD_GRADIENT_ANGLE,
                [
                    (0.0, Color::WHITE.alpha(0.06)),
                    (1.0, Color::WHITE.alpha(0.015)),
                ],
            )
            .border(1.0, Color::WHITE.alpha(0.14))
            .hover_border(Color::WHITE.alpha(0.28));
    }

    if indeterminate {
        box_el = box_el.child(icons::icon_el(icons::minus_mark(Color::WHITE), 10.5));
    } else if checked {
        box_el = box_el.child(icons::icon_el(icons::check(Color::WHITE), 10.5));
    }

    box_el
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MorphPhase {
    Idle,
    Loading,
    Success,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSurface {
    /// Frosted translucent glass gradient (`MorphStatusButton` default).
    FrostedGlass,
    /// `FrostedGlass` with its backdrop blur dropped, for the frames a dropdown is open over it.
    FrostedGlassFlat,
    /// Frosted glass gradient without backdrop blur over solid backgrounds.
    FrostedNoBlur,
    /// Solid dark `#151515` obsidian surface (used on NVIDIA Profile Apply).
    DarkObsidian,
}

/// Tear action button supporting idle/loading (GPU spinner arc)/success states,
/// frosted glass or `#151515` dark surface, optional secondary count badge
/// (e.g., `Uninstall` + muted `3`), and optional 1px-inset living crimson/teal wash.
#[allow(clippy::too_many_arguments)]
pub fn morph_button_styled(
    key: impl Into<String>,
    label: impl Into<String>,
    secondary_label: Option<String>,
    icon: Option<Shape>,
    loading: bool,
    height: f32,
    disabled: bool,
    surface: ButtonSurface,
    ambient: Option<AmbientTone>,
    phase: MorphPhase,
    on_press: impl Fn(&mut TearState, &mut Tx) + 'static,
    glass: Option<(f32, f32, f32)>,
    morph: Option<&crate::state::ButtonMorphAnim>,
) -> El {
    let label_str = label.into();
    let text_color = if disabled && phase == MorphPhase::Idle {
        Color::WHITE.alpha(0.32)
    } else if phase != MorphPhase::Idle {
        match surface {
            ButtonSurface::FrostedGlass | ButtonSurface::FrostedGlassFlat => match phase {
                MorphPhase::Loading => Color::WHITE.alpha(0.69),
                _ => Color::WHITE.alpha(0.85),
            },
            _ => Color::WHITE.alpha(0.92),
        }
    } else {
        Color::WHITE.alpha(0.92)
    };
    let border_color = if disabled && phase == MorphPhase::Idle {
        Color::WHITE.alpha(0.07)
    } else if phase != MorphPhase::Idle {
        match surface {
            ButtonSurface::FrostedGlass | ButtonSurface::FrostedGlassFlat => match phase {
                MorphPhase::Loading => Color::WHITE.alpha(0.105),
                _ => Color::WHITE.alpha(0.12),
            },
            _ => Color::WHITE.alpha(0.13),
        }
    } else if ambient.is_some() {
        Color::WHITE.alpha(0.16)
    } else {
        Color::WHITE.alpha(0.13)
    };
    let font_style = if height >= 30.0 {
        theme::FONT_BUTTON_MD
    } else {
        theme::FONT_BUTTON
    };
    let morph_anim = morph;
    let (label_y, label_a, icon_s) = match morph_anim.map(|a| (a.swap_stage, a.swap_t)) {
        None => (0.0, 1.0, 1.0),
        Some((0, _)) => (0.0, 1.0, 1.0),
        Some((1, p)) => {
            let e = p * p;
            (-7.5 * e, 1.0 - e, 1.0 - 0.55 * e)
        }
        Some((2, p)) => {
            let e = 1.0 - (1.0f32 - p).powi(3);
            (7.5 * (1.0 - e), e, 0.45 + 0.55 * e + (p * std::f32::consts::PI).sin() * 0.14)
        }
        _ => (0.0, 1.0, 1.0),
    };
    let display_label = match morph_anim {
        Some(a) => a.shown_label.clone(),
        None => label_str.clone(),
    };
    let display_sec = match morph_anim {
        Some(a) => a.shown_secondary.clone(),
        None => secondary_label.clone(),
    };
    let mut content = row()
        .key("content")
        .center_y()
        .gap(6.0);

    if loading {
        content = content.child(
            el().key("spinner")
                .size(12.0, 12.0)
                .shrink_by(0.0)
                .opacity(label_a)
                .scale_xy(icon_s, icon_s)
                .transition(Transition::none())
                .shader(spinner_arc_shader(Color::WHITE.alpha(0.88))),
        );
    } else if let Some(shape) = icon {
        content = content.child(
            icons::icon_el(shape, 12.0)
                .opacity(label_a)
                .scale_xy(icon_s, icon_s)
                .transition(Transition::none()),
        );
    }

    let label_color = Color {
        r: text_color.r,
        g: text_color.g,
        b: text_color.b,
        a: text_color.a * label_a,
    };
    content = content.child(
        text(display_label.clone())
            .key("label")
            .font(font_style)
            .color(label_color)
            .transform_matrix([1.0, 0.0, 0.0, 1.0, 0.0, label_y])
            .transition(Transition::none()),
    );

    if let Some(sec) = display_sec {
        let count_base = if disabled { 0.28 } else { 0.60 };
        content = content.child(
            text(sec)
                .key("count")
                .font(theme::font_tnum(11.0, 500.0))
                .color(Color::WHITE.alpha(count_base * label_a))
                .transform_matrix([1.0, 0.0, 0.0, 1.0, 0.0, label_y])
                .transition(Transition::none()),
        );
    }

    let truly_disabled = disabled && phase == MorphPhase::Idle;
    let locked = phase != MorphPhase::Idle;
    let interactive = !truly_disabled && !locked;
    let key_str = key.into();

    let mut btn = el()
        .key(key_str.clone())
        .role("button")
        .label(label_str)
        .h(height)
        .shrink_by(0.0)
        .center()
        .radius(8.0)
        .clip_rounded(8.0)
        .border(1.0, border_color);
    if let Some(anim) = morph_anim {
        btn = btn.w(anim.cur_w);
    }

    if truly_disabled {
        btn = btn
            .fill(Color::srgba_u8(16, 16, 16, 200));
    } else {
        btn = match surface {
            ButtonSurface::FrostedGlass | ButtonSurface::FrostedGlassFlat => {
                let glass_stops: &[(f32, Color)] = if locked {
                    match phase {
                        MorphPhase::Loading => &[
                            (0.0, Color::WHITE.alpha(0.06)),
                            (1.0, Color::WHITE.alpha(0.03)),
                        ],
                        MorphPhase::Success => &[
                            (0.0, Color::WHITE.alpha(0.07)),
                            (1.0, Color::WHITE.alpha(0.035)),
                        ],
                        MorphPhase::Idle => &theme::BUTTON_GLASS_STOPS,
                    }
                } else {
                    &theme::BUTTON_GLASS_STOPS
                };
                let glass = btn.linear_gradient(PI, glass_stops);
                if surface == ButtonSurface::FrostedGlass {
                    glass.backdrop_blur(BackdropBlur::new(16.0))
                } else {
                    glass
                }
            }
            ButtonSurface::FrostedNoBlur => btn
                .fill(Color::srgba_u8(15, 15, 15, 255))
                .linear_gradient(PI, &theme::BUTTON_GLASS_STOPS),
            // Already 88% opaque: a backdrop blur here is invisible but costs a pass split.
            ButtonSurface::DarkObsidian => btn.fill(Color::srgba_u8(21, 21, 21, 224)),
        }
        .box_shadow(theme::BUTTON_INSET_BOTTOM_SHADOW)
        .box_shadow(theme::BUTTON_SHADOW);
        if interactive {
            let hover_fill_c = match surface {
                ButtonSurface::DarkObsidian => theme::BG_BUTTON_DARK_HOVER,
                _ => Color::WHITE.alpha(0.06),
            };
            btn = btn
                .hover_fill(hover_fill_c)
                .hover_border(Color::WHITE.alpha(0.22))
                .press_scale(0.96)
                .focusable(true)
                .cursor(Cursor::Pointer)
                .on_press(move |st: &mut TearState, tx: &mut Tx| {
                    st.play_sound(SoundCue::ButtonPress);
                    on_press(st, tx);
                })
                .attach_glass_tracking(&key_str);
        }
    }

    // 1px inset rounded-[7px] living ambient crimson/teal wash
    let ambient_alpha = match morph_anim {
        Some(a) => a.ambient_alpha,
        None => 1.0,
    };
    if let Some(tone) = ambient && !truly_disabled && (morph_anim.is_none() || ambient_alpha > 0.002) {
        btn = btn.child(
            el().key("ambient")
                .pin(Some(1.0), Some(1.0), Some(1.0), Some(1.0))
                .radius(7.0)
                .clip_rounded(7.0)
                .opacity(ambient_alpha.clamp(0.0, 1.0))
                .shader(ambient_button_shader(tone)),
        );
    }

    // STEP4 Apple Liquid Glass hover rim (radius 8.0) on interactive buttons.
    if interactive && !truly_disabled {
        if let Some((gx, gy, gi)) = glass {
            btn = btn.child(
                el().key("liquid-glass-hover")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .shader(liquid_glass_hover_shader(gx, gy, gi, 8.0))
                    .a11y_hidden(),
            );
        }
    }

    btn.child(content)
}

/// Convenience frosted-glass `MorphStatusButton`.
#[allow(clippy::too_many_arguments)]
pub fn morph_button(
    key: impl Into<String>,
    label: impl Into<String>,
    icon: Option<Shape>,
    loading: bool,
    height: f32,
    disabled: bool,
    ambient: Option<AmbientTone>,
    phase: MorphPhase,
    on_press: impl Fn(&mut TearState, &mut Tx) + 'static,
    glass: Option<(f32, f32, f32)>,
    morph: Option<&crate::state::ButtonMorphAnim>,
) -> El {
    morph_button_styled(
        key,
        label,
        None,
        icon,
        loading,
        height,
        disabled,
        ButtonSurface::FrostedGlass,
        ambient,
        phase,
        on_press,
        glass,
        morph,
    )
}

pub fn morph_button_noblur(
    key: impl Into<String>,
    label: impl Into<String>,
    icon: Option<Shape>,
    loading: bool,
    height: f32,
    disabled: bool,
    ambient: Option<AmbientTone>,
    phase: MorphPhase,
    on_press: impl Fn(&mut TearState, &mut Tx) + 'static,
    glass: Option<(f32, f32, f32)>,
    morph: Option<&crate::state::ButtonMorphAnim>,
) -> El {
    morph_button_styled(
        key,
        label,
        None,
        icon,
        loading,
        height,
        disabled,
        ButtonSurface::FrostedNoBlur,
        ambient,
        phase,
        on_press,
        glass,
        morph,
    )
}

/// The 44px drop shadow under an open dropdown. It only exists once the box has stopped
/// moving, fading in over the settled box, so no frame draws a shadow for a new size.
pub fn dropdown_shadow(rev: &crate::state::MenuReveal, y: f32, alpha: f32) -> Option<Shadow> {
    (rev.shadow > 0.001).then(|| Shadow {
        x: 0.0,
        y,
        blur: 44.0,
        spread: 0.0,
        color: Color::BLACK.alpha(alpha * rev.shadow.clamp(0.0, 1.0)),
        inset: false,
    })
}

/// Frosted 34px floating search bar used in General, Debloating, and Services toolbars.
pub fn frosted_search_bar(
    s: &TearState,
    key: &'static str,
    edit: &TextEdit,
    placeholder: &'static str,
    on_edit: fn(&mut TearState) -> &mut TextEdit,
    on_clear: fn(&mut TearState, &mut Tx),
) -> El {
    let has_text = !edit.text.is_empty();

    let input = text_input(edit, theme::FONT_CONTROL)
        .key("input")
        .single_line()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .color(Color::WHITE)
        .placeholder(placeholder, Color::WHITE.alpha(0.38))
        .on_edit(on_edit)
        // Typed edits land at once by default; let the results glide to their new places.
        .animate_edit_layout();

    let mut bar = row()
        .key(key)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h(34.0)
        .pl(11.0)
        .pr(6.0)
        .gap(8.0)
        .center_y()
        .radius(9.0)
        .fill(Color::srgba_u8(16, 16, 16, 168))
        .backdrop_blur(BackdropBlur::new(5.0))
        .border(1.0, theme::BORDER_CONTROL)
        .hover_border(theme::BORDER_CONTROL_HOVER)
        .no_window_drag()
        .attach_glass_tracking(key)
        .child(icons::icon_el(
            icons::search(Color::WHITE.alpha(0.58)),
            14.0,
        ))
        .child(input);

    if let Some(rim) = glass_rim_overlay(s, key, 9.0) {
        bar = bar.child(rim);
    }

    if has_text {
        bar = bar.child(
            el().key("clear")
                .role("button")
                .label("Clear search")
                .size(20.0, 20.0)
                .shrink_by(0.0)
                .center()
                .radius(5.0)
                .cursor(Cursor::Pointer)
                .hover_fill(Color::WHITE.alpha(0.10))
                .on_press(on_clear)
                .child(icons::icon_el(
                    icons::x_mark(Color::WHITE.alpha(0.65)),
                    12.0,
                )),
        );
    }

    bar
}

/// Compact 34x34 frosted square icon button (Refresh / Reset).
pub fn frosted_icon_button(
    key: &'static str,
    aria_label: &'static str,
    icon: Shape,
    disabled: bool,
    on_press: fn(&mut TearState, &mut Tx),
    glass: Option<(f32, f32, f32)>,
) -> El {
    let mut btn = el()
        .key(key)
        .role("button")
        .label(aria_label)
        .size(34.0, 34.0)
        .shrink_by(0.0)
        .center()
        .radius(9.0)
        .fill(Color::srgba_u8(18, 18, 18, 224))
        .border(1.0, theme::BORDER_CONTROL)
        .no_window_drag()
        .child(icons::icon_el(icon, 13.5));

    if !disabled {
        btn = btn
            .focusable(true)
            .cursor(Cursor::Pointer)
            .hover_border(theme::BORDER_CONTROL_HOVER)
            .press_scale(0.95)
            .on_press(move |st: &mut TearState, tx: &mut Tx| {
                st.play_sound(SoundCue::ButtonPress);
                on_press(st, tx);
            })
            .attach_glass_tracking(key);
        if let Some((gx, gy, gi)) = glass {
            btn = btn.child(
                el().key("liquid-glass-hover")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .shader(liquid_glass_hover_shader(gx, gy, gi, 9.0))
                    .a11y_hidden(),
            );
        }
    } else {
        btn = btn.opacity(0.45);
    }

    btn
}

/// Custom Windows-style top-right caption buttons (`─`, `✕`): sleek inset rounded
/// dark-glass pills `32 x 26` (`radius(7.0)`) with `gap(4.0)`, `pr(6.0)` inside the
/// `TITLEBAR_H` row.
pub fn window_caption_buttons(s: &TearState) -> El {
    row()
        .key("window-captions")
        .h(theme::TITLEBAR_H)
        .shrink_by(0.0)
        .center_y()
        .no_window_drag()
        .pr(6.0)
        .gap(4.0)
        .transition(Transition::none())
        .child(caption_btn(
            s,
            0,
            "caption-min",
            "Minimize",
            s.hovered_caption == Some(0),
            icons::caption_minimize,
            Color::WHITE.alpha(0.085),
            Color::WHITE.alpha(0.14),
            Color::WHITE.alpha(0.14),
            |_, tx| {
                if !crate::sys::SANDBOX {
                    tx.minimize();
                }
            },
        ))
        .child(caption_btn(
            s,
            1,
            "caption-close",
            "Close",
            s.hovered_caption == Some(1),
            icons::caption_close,
            Color::srgba_u8(220, 48, 48, 198),
            Color::srgba_u8(255, 130, 130, 76),
            Color::srgba_u8(185, 32, 32, 224),
            |_, tx| {
                if !crate::sys::SANDBOX {
                    tx.close_window();
                }
            },
        ))
}

fn caption_btn(
    s: &TearState,
    idx: u8,
    key: &'static str,
    label: &'static str,
    hovered: bool,
    glyph: fn(Color) -> Shape,
    hover_fill: Color,
    hover_border: Color,
    press_fill: Color,
    action: fn(&mut TearState, &mut Tx),
) -> El {
    // Resting glyph `WHITE .64` brightens to full `WHITE` on hover (canvas shapes are not
    // tinted by `group_color`, so the hovered caption is tracked in state instead).
    let glyph_color = if hovered { Color::WHITE } else { Color::WHITE.alpha(0.64) };
    let mut btn = el().key(key)
        .role("button")
        .label(label)
        .size(32.0, 26.0)
        .center()
        .radius(7.0)
        .transition(Transition::none())
        .fill(Color::TRANSPARENT)
        .border(1.0, Color::TRANSPARENT)
        .cursor(Cursor::Pointer)
        .hover_group()
        .hover_fill(hover_fill)
        .hover_border(hover_border)
        .press_fill(press_fill)
        .press_scale(0.94)
        .on_layout({
            let k = key.to_string();
            move |st: &mut TearState, r: [f32; 4]| st.set_glass_rect(&k, r)
        })
        .on_hover_change({
            let k = key.to_string();
            move |st: &mut TearState, inside: bool, _tx: &mut Tx| {
                if inside {
                    st.hovered_caption = Some(idx);
                } else if st.hovered_caption == Some(idx) {
                    st.hovered_caption = None;
                }
                st.set_glass_hover(&k, inside);
            }
        })
        .on_pointer_move_local({
            let k = key.to_string();
            move |st: &mut TearState, p: PointerEvent, _tx: &mut Tx| {
                st.set_glass_pointer_event(&k, p)
            }
        })
        .on_press(action);

    if let Some((_gx, _gy, gi, dx, dy)) = s.glass_hover_state(key) {
        btn = btn
            .transform_matrix([1.0, 0.0, 0.0, 1.0, dx * 1.5, dy * 1.0])
            .scale_xy(1.0 + 0.015 * gi, 1.0 + 0.015 * gi);
    }
    if let Some(rim) = glass_rim_overlay(s, key, 7.0) {
        btn = btn.child(rim);
    }
    btn.child(icons::icon_el(glyph(glyph_color), 10.0).group_color(Color::WHITE))
}
