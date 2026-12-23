//! General view: floating frosted Search + Sort toolbar and 2-column grid of
//! all Tear Windows tweaks with embedded frosted-glass icons, per-option sort
//! icons, dark obsidian NVIDIA Apply button, and featured WGSL dither cards.

use rune::{BackdropBlur, Color, Cursor, El, PointerEvent, ScrollSpec, Transition, Tx, col, el, row, text};

use crate::data::general_tweaks::{
    CardAction, GENERAL_TWEAKS, GeneralSortOption, GeneralTweakSpec,
};
use crate::icons;
use crate::shaders::featured_dither_shader;
use crate::state::{Menu, TearState};
use crate::theme;
use crate::ui::{
    ButtonSurface, GlassTrackingExt, MorphPhase, frosted_search_bar, glass_hover_rim, glass_rim_overlay,
    morph_button_styled, tear_card, tear_switch,
};

/// Floating frosted toolbar rendered inside the main pane's titlebar band.
pub fn general_toolbar(s: &TearState) -> El {
    let search = frosted_search_bar(
        s,
        "general-search",
        &s.general_query,
        "Search…",
        |st| &mut st.general_query,
        |st, _| st.general_query.clear(),
    );

    let sort_animating = s.general_sort_open || s.general_sort_reveal.t > 0.001;
    let mut sort_trigger = if sort_animating {
        el()
            .key("general-sort-wrap")
            .w(160.0)
            .h(34.0)
            .shrink_by(0.0)
            .no_window_drag()
            .on_layout(|st: &mut TearState, rect| {
                st.general_sort_anchor = rect;
            })
    } else {
        el()
            .key("general-sort-wrap")
            .w(160.0)
            .h(34.0)
            .shrink_by(0.0)
            .no_window_drag()
            .on_layout(|st: &mut TearState, rect| {
                st.general_sort_anchor = rect;
            })
            .child(
                col()
                    .key("general-sort-closed")
                    .transition(Transition::none())
                    .mount_whole()
                    .w_full()
                    .h_full()
                    .radius(9.0)
                    .clip_rounded(9.0)
                    .fill(Color::srgba_u8(16, 16, 16, 168))
                    .backdrop_blur(BackdropBlur::new(12.0))
                    .border(1.0, Color::WHITE.alpha(0.09))
                    .hover_border(Color::WHITE.alpha(0.14))
                    .attach_glass_tracking("general-sort-closed")
                    .child(general_sort_trigger(s, 0.0)),
            )
    };
    if let Some(rim) = glass_rim_overlay(s, "general-sort-closed", 9.0) {
        sort_trigger = sort_trigger.child(rim);
    }

    row()
        .key("general-toolbar")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .pl(18.0)
        .pr(10.0)
        .gap(8.0)
        .center_y()
        .child(search)
        .child(sort_trigger)
}

/// Overlay dropdown menu for General Sort rendered at the top of the main pane so it never clips.
fn general_sort_trigger(s: &TearState, t: f32) -> El {
    row()
        .key("general-sort-button")
        .role("button")
        .label("Sort general settings")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .w_full()
        .h(32.0)
        .shrink_by(0.0)
        .px(11.0)
        .justify_between()
        .center_y()
        .gap(8.0)
        .hover_group()
        .on_press(|st: &mut TearState| {
            st.toggle_menu(Menu::GeneralSort);
        })
        .child(
            row()
                .gap(7.0)
                .center_y()
                .shrink()
                .min_w(0.0)
                .child(icons::icon_el(
                    icons::arrow_up_down(Color::WHITE.alpha(0.64)),
                    13.5,
                ))
                .child(
                    text(s.general_sort.label())
                        .font(theme::FONT_CONTROL)
                        .color(Color::WHITE.alpha(0.84))
                        .group_color(Color::WHITE)
                        .truncate(),
                ),
        )
        .child(icons::icon_el(
            icons::chevron_down_rotated(Color::WHITE.alpha(0.52), std::f32::consts::PI * t),
            12.5,
        ))
}

pub fn general_sort_overlay(s: &TearState) -> Option<El> {
    let open = s.general_sort_open;
    let rev_t = s.general_sort_reveal.t;
    if !open && rev_t <= 0.001 {
        return None;
    }
    let [ax, ay, _aw, _ah] = s.general_sort_anchor;

    let t_clamped = rev_t.clamp(0.0, 1.0);
    let border_a = 0.09 + (0.13 - 0.09) * t_clamped;
    let border_c = Color::WHITE.alpha(border_a);
    let hover_border_c = if open {
        Color::WHITE.alpha(0.13)
    } else {
        Color::WHITE.alpha(0.14)
    };
    let trigger = general_sort_trigger(s, t_clamped);

    const OPTIONS_H: f32 = 8.0 + 5.0 * 31.0;
    const FULL_H: f32 = 1.0 + OPTIONS_H;
    let overshoot_px = (rev_t - 1.0).max(0.0) * 80.0;
    let drawer_h = FULL_H * t_clamped + overshoot_px;
    let mut options = col().key("general-sort-options").py(4.0).h(OPTIONS_H).shrink_by(0.0);
    for opt in GeneralSortOption::ALL {
        let active = s.general_sort == opt;
        let icon_color = if active {
            Color::WHITE
        } else {
            Color::WHITE.alpha(0.46)
        };
        let pid = opt;
        let mut row_el = row()
            .key(format!("sort-{}", opt.label()))
            .role("option")
            .label(opt.label())
            .checked(active)
            .cursor(Cursor::Pointer)
            .w_full()
            .h(31.0)
            .px(11.0)
            .justify_between()
            .center_y()
            .gap(8.0)
            .hover_group()
            .fill(if active {
                Color::WHITE.alpha(0.04)
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(Color::WHITE.alpha(0.035))
            .on_press(move |st: &mut TearState| {
                st.general_sort = pid;
                st.close_menu(Menu::GeneralSort);
            })
            .child(
                row()
                    .gap(9.0)
                    .center_y()
                    .min_w(0.0)
                    .child(
                        icons::icon_el(icons::general_sort_icon(opt, icon_color), 15.0)
                            .group_color(Color::WHITE),
                    )
                    .child(
                        text(opt.label())
                            .font(theme::font_sans(12.0, if active { 500.0 } else { 400.0 }))
                            .color(if active {
                                Color::WHITE
                            } else {
                                Color::WHITE.alpha(0.56)
                            })
                            .group_color(Color::WHITE)
                            .truncate(),
                    ),
            );
        if active {
            row_el = row_el.child(icons::icon_el(icons::check(Color::WHITE), 12.0).shrink_by(0.0));
        }
        options = options.child(row_el);
    }

    let divider = crate::ui::inset_divider(10.0, 0.075).key("general-sort-divider");
    let drawer_content = col()
        .key("general-sort-drawer-content")
        .w_full()
        .h(FULL_H)
        .absolute(0.0, 0.0)
        .child(divider)
        .child(options);

    let drawer = el()
        .key("general-sort-drawer")
        .w_full()
        .h(drawer_h)
        .shrink_by(0.0)
        .clip_rounded(0.0)
        .child(drawer_content);

    let box_h = 34.0 + drawer_h;
    let mut box_el = col()
        .key("general-sort-box")
        .transition(Transition::none())
        .mount_whole()
        .pin(Some(ax - theme::SIDEBAR_W), Some(ay), None, None)
        .w(160.0)
        .h(box_h)
        .radius(9.0)
        .clip_rounded(9.0)
        .fill(Color::srgba_u8(16, 16, 16, 168))
        .backdrop_blur(BackdropBlur::new(12.0))
        .border(1.0, border_c)
        .hover_border(hover_border_c)
        .on_hover_change({
            let k = "general-sort-box".to_string();
            move |st: &mut TearState, inside: bool, _tx: &mut Tx| st.set_glass_hover(&k, inside)
        })
        .on_pointer_move_local({
            let k = "general-sort-box".to_string();
            move |st: &mut TearState, p: PointerEvent, _tx: &mut Tx| {
                st.set_glass_pointer_event(&k, p)
            }
        })
        .child(trigger)
        .child(drawer);
    if let Some(shadow) = crate::ui::dropdown_shadow(&s.general_sort_reveal, 20.0, 0.68) {
        box_el = box_el.box_shadow(shadow);
    }
    if !s.general_sort_reveal.active {
        if let Some(rim) = glass_rim_overlay(s, "general-sort-box", 9.0) {
            box_el = box_el.child(rim);
        }
    }

    let mut root = el()
        .key("general-sort-overlay")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .transition(Transition::none());
    if open {
        root = root.child(
            el().key("general-sort-backdrop")
                .transition(Transition::none())
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .on_press(|st: &mut TearState| {
                    st.close_menu(Menu::GeneralSort);
                }),
        );
    }
    Some(root.child(box_el))
}

pub fn general_view(s: &TearState) -> El {
    let query = s.general_query.text.trim().to_lowercase();
    let mut items: Vec<(usize, &GeneralTweakSpec, bool)> = GENERAL_TWEAKS
        .iter()
        .enumerate()
        .filter_map(|(idx, spec)| {
            let enabled = s.general_enabled.contains(spec.id);
            if !query.is_empty()
                && !spec.title.to_lowercase().contains(&query)
                && !spec.description.to_lowercase().contains(&query)
            {
                return None;
            }
            Some((idx, spec, enabled))
        })
        .collect();

    match s.general_sort {
        GeneralSortOption::Default => items.sort_by_key(|(idx, _, _)| *idx),
        GeneralSortOption::NameAsc => items.sort_by(|a, b| a.1.title.cmp(b.1.title)),
        GeneralSortOption::NameDesc => items.sort_by(|a, b| b.1.title.cmp(a.1.title)),
        GeneralSortOption::EnabledFirst => {
            items.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)))
        }
        GeneralSortOption::DisabledFirst => {
            items.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(&b.0)))
        }
    }

    let mut grid = el()
        .key("general-grid")
        .w_full()
        .equal_columns(2)
        .gap(11.0);

    for (_, spec, enabled) in &items {
        grid = grid.child(tweak_card(s, spec, *enabled));
    }

    let mut content = col()
        .key("general-view")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .px(18.0)
        .pt(62.0)
        .pb(18.0)
        .child(grid);

    if items.is_empty() {
        content = content.child(
            el().key("general-empty")
                .w_full()
                .py(28.0)
                .center()
                .child(
                    text(format!("No results for \"{}\"", s.general_query.text.trim()))
                        .font(theme::FONT_BODY)
                        .color(theme::TEXT_SUBTLE),
                ),
        );
    }

    content
}

/// Marks a card that only starts working after Windows restarts.
fn restart_badge() -> El {
    row()
        .key("restart-badge")
        .label("Needs a Windows restart")
        .h(20.0)
        .px(7.0)
        .gap(4.0)
        .center_y()
        .shrink_by(0.0)
        .radius(10.0)
        .fill(theme::RESTART.alpha(0.10))
        .border(1.0, theme::RESTART.alpha(0.20))
        .child(icons::icon_el(icons::rotate_cw(theme::RESTART), 10.5))
        .child(text("Restart").font(theme::FONT_MICRO).color(theme::RESTART))
}

fn tweak_card(s: &TearState, spec: &GeneralTweakSpec, enabled: bool) -> El {
    let mut card = tear_card(s, spec.id).h(168.0).justify_between();

    if let Some(accent) = spec.accent {
        let charge = s.featured_charge(spec.id);
        let sweeps = s.featured_sweeps(spec.id);
        card = card.child(
            el().key("dither-bg")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .shader(featured_dither_shader(accent, charge, sweeps)),
        );
    }

    let header = col()
        .key("header")
        .w_full()
        .px(16.0)
        .pt(13.0)
        .child(
            row()
                .pb(11.0)
                .gap(10.0)
                .center_y()
                .child(icons::general_glass_icon_glow(spec.icon, 24.0, crate::shaders::srgb_u8_f32(66, 153, 255), s.general_icon_glow(spec.id)))
                .child(
                    text(spec.title)
                        .font(theme::FONT_CARD_TITLE)
                        .color(theme::TEXT_TITLE)
                        .truncate()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0),
                )
                .children(spec.needs_reboot.then(restart_badge)),
        )
        .child(crate::ui::inset_divider(0.0, 0.075));

    let desc = text(spec.description)
        .key("desc")
        .w_full()
        .px(16.0)
        .pt(10.0)
        .font(theme::FONT_BODY)
        .color(theme::TEXT_MUTED)
        .wrap();

    let id = spec.id;
    let has_accent = spec.accent.is_some();

    let action_el = match spec.action {
        CardAction::Apply => {
            let loading = s.nvidia_apply_phase == MorphPhase::Loading;
            let (label, icon, disabled) = match s.nvidia_apply_phase {
                MorphPhase::Idle => (if enabled { "Reapply" } else { "Apply" }, None, false),
                MorphPhase::Loading => ("Applying…", None, true),
                MorphPhase::Success => ("Applied", Some(icons::check(theme::ACCENT_GPU)), true),
            };
            morph_button_styled(
                format!("{id}-apply"),
                label,
                None,
                icon,
                loading,
                26.0,
                disabled,
                ButtonSurface::DarkObsidian,
                None,
                s.nvidia_apply_phase,
                |st, _| st.trigger_nvidia_apply(),
                glass_hover_rim(s, &format!("{id}-apply")),
                            s.button_morphs.get(&format!("{id}-apply")),
            )
        }
        CardAction::Switch => tear_switch(
            s,
            format!("{id}-switch"),
            enabled,
            format!("Toggle {}", spec.title),
            move |st, next, _| st.toggle_general_tweak(id, next, has_accent),
        ),
    };

    // The most useful thing to know about this card right now.
    let hint = if let Some(why) = s.live.blocked.get(id) {
        *why
    } else if enabled && s.live.already_set.contains(id) {
        "Already set by Windows or you"
    } else if let Some(note) = s.live.notes.get(id) {
        *note
    } else {
        spec.warning.unwrap_or("")
    };
    let mut footer_left = row().key("footer-hint").grow(1.0).shrink().min_w(0.0).gap(8.0).center_y();
    if spec.warning.is_some() {
        footer_left = footer_left.child(icons::red_warning_icon(20.0));
    }
    if s.live.needs_admin.contains(id) {
        footer_left = footer_left.child(icons::icon_el(icons::lock(Color::WHITE.alpha(0.42)), 13.0));
    }
    if !hint.is_empty() {
        footer_left = footer_left.child(
            text(hint)
                .font(theme::FONT_MICRO)
                .color(theme::TEXT_DIM)
                .shrink()
                .min_w(0.0)
                .wrap()
                .max_lines(2),
        );
    }
    let footer = row()
        .key("footer")
        .w_full()
        .px(15.0)
        .pb(15.0)
        .gap(10.0)
        .center_y()
        .justify_between()
        .child(footer_left)
        .child(action_el);

    card.child(
        col()
            .key("top")
            .w_full()
            .child(header)
            .child(desc),
    )
    .child(footer)
}
