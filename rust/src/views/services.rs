//! Services view: floating frosted Filter + Reset toolbar, crimson WGSL-dithered
//! Disable Defender featured card, and 4 single-elevation frosted category cards
//! with expandable Windows service units and bold glow-free status typography.

use rune::{BackdropBlur, Color, Cursor, El, PointerEvent, ScrollSpec, Transition, Tx, col, el, row, text};

use crate::data::general_tweaks::GeneralIconKind;
use crate::data::services::{
    DEFENDER_DESC, DEFENDER_TITLE, DEFENDER_WARNING, SERVICE_CATEGORIES, ServiceCategory,
    ServiceCategoryId, ServiceSubgroup, ServicesFilterOption, SubgroupState, WindowsServiceUnit, service_warning,
};
use crate::icons;
use crate::shaders::{FeaturedAccent, featured_dither_shader};
use crate::state::{Menu, TearState};
use crate::sys::engine::UnitNote;
use crate::theme;
use crate::ui::MorphPhase;
use crate::ui::{
    frosted_icon_button, frosted_search_bar, glass_hover_rim, glass_rim_overlay, morph_button,
    morph_button_noblur, tear_card,
    tear_checkbox, tear_switch,
};
use crate::ui::GlassTrackingExt;

pub fn services_toolbar(s: &TearState) -> El {
    let search = frosted_search_bar(
        s,
        "services-search",
        &s.services_query,
        "Filter services…",
        |st| &mut st.services_query,
        |st, _| st.services_query.clear(),
    );

    let filter_animating = s.services_filter_open || s.services_filter_reveal.t > 0.001;
    let mut filter_trigger = if filter_animating {
        el()
            .key("services-filter-wrap")
            .w(142.0)
            .h(34.0)
            .shrink_by(0.0)
            .no_window_drag()
            .on_layout(|st: &mut TearState, rect| {
                st.services_filter_anchor = rect;
            })
    } else {
        el()
            .key("services-filter-wrap")
            .w(142.0)
            .h(34.0)
            .shrink_by(0.0)
            .no_window_drag()
            .on_layout(|st: &mut TearState, rect| {
                st.services_filter_anchor = rect;
            })
            .child(
                col()
                    .key("services-filter-closed")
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
                    .child(services_filter_trigger(s, 0.0))
                    .attach_glass_tracking("services-filter-closed"),
            )
    };
    if let Some(rim) = glass_rim_overlay(s, "services-filter-closed", 9.0) {
        filter_trigger = filter_trigger.child(rim);
    }

    let can_reset = s.can_reset_services();
    let reset_btn = frosted_icon_button(
        "services-reset-button",
        "Restore default services",
        icons::rotate_ccw(Color::WHITE.alpha(if can_reset { 0.68 } else { 0.28 })),
        !can_reset,
        |st, _| st.reset_services(),
        glass_hover_rim(s, "services-reset-button"),
    );

    row()
        .key("services-toolbar")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .pl(18.0)
        .pr(10.0)
        .gap(8.0)
        .center_y()
        .child(search)
        .child(filter_trigger)
        .child(reset_btn)
}

fn services_filter_trigger(s: &TearState, t: f32) -> El {
    row()
        .key("services-filter-button")
        .role("button")
        .label("Filter services by state")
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
            st.toggle_menu(Menu::ServicesFilter);
        })
        .child(
            row()
                .gap(7.0)
                .center_y()
                .shrink()
                .min_w(0.0)
                .child(icons::icon_el(
                    icons::filter(Color::WHITE.alpha(0.62)),
                    12.5,
                ))
                .child(
                    text(s.services_filter.label())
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

pub fn services_filter_overlay(s: &TearState) -> Option<El> {
    let open = s.services_filter_open;
    let rev_t = s.services_filter_reveal.t;
    if !open && rev_t <= 0.001 {
        return None;
    }
    let [ax, ay, _aw, _ah] = s.services_filter_anchor;

    let t_clamped = rev_t.clamp(0.0, 1.0);
    let border_a = 0.09 + (0.13 - 0.09) * t_clamped;
    let border_c = Color::WHITE.alpha(border_a);
    let hover_border_c = if open {
        Color::WHITE.alpha(0.13)
    } else {
        Color::WHITE.alpha(0.14)
    };

    let trigger = services_filter_trigger(s, t_clamped);

    const OPTIONS_H: f32 = 8.0 + 4.0 * 31.0;
    const FULL_H: f32 = 1.0 + OPTIONS_H;
    let overshoot_px = (rev_t - 1.0).max(0.0) * 80.0;
    let drawer_h = FULL_H * t_clamped + overshoot_px;
    let mut options = col().key("services-filter-options").py(4.0).h(OPTIONS_H).shrink_by(0.0);
    for opt in ServicesFilterOption::ALL {
        let active = s.services_filter == opt;
        let pid = opt;
        let mut row_el = row()
            .key(format!("fopt-{}", opt.label()))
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
                Color::WHITE.alpha(0.05)
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(Color::WHITE.alpha(0.035))
            .on_press(move |st: &mut TearState| {
                st.services_filter = pid;
                st.close_menu(Menu::ServicesFilter);
            })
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
            );
        if active {
            row_el = row_el.child(icons::icon_el(icons::check(Color::WHITE), 12.0));
        }
        options = options.child(row_el);
    }

    let divider = crate::ui::inset_divider(10.0, 0.075).key("services-filter-divider");
    let drawer_content = col()
        .key("services-filter-drawer-content")
        .w_full()
        .h(FULL_H)
        .absolute(0.0, 0.0)
        .child(divider)
        .child(options);

    let drawer = el()
        .key("services-filter-drawer")
        .w_full()
        .h(drawer_h)
        .shrink_by(0.0)
        .clip_rounded(0.0)
        .child(drawer_content);

    let box_h = 34.0 + drawer_h;
    let mut box_el = col()
        .key("services-filter-box")
        .transition(Transition::none())
        .mount_whole()
        .pin(Some(ax - theme::SIDEBAR_W), Some(ay), None, None)
        .w(142.0)
        .h(box_h)
        .radius(9.0)
        .clip_rounded(9.0)
        .fill(Color::srgba_u8(16, 16, 16, 168))
        .backdrop_blur(BackdropBlur::new(12.0))
        .border(1.0, border_c)
        .hover_border(hover_border_c)
        .on_hover_change({
            let k = "services-filter-box".to_string();
            move |st: &mut TearState, inside: bool, _tx: &mut Tx| st.set_glass_hover(&k, inside)
        })
        .on_pointer_move_local({
            let k = "services-filter-box".to_string();
            move |st: &mut TearState, p: PointerEvent, _tx: &mut Tx| {
                st.set_glass_pointer_event(&k, p)
            }
        })
        .child(trigger)
        .child(drawer);
    if let Some(shadow) = crate::ui::dropdown_shadow(&s.services_filter_reveal, 20.0, 0.68) {
        box_el = box_el.box_shadow(shadow);
    }
    if !s.services_filter_reveal.active {
        if let Some(rim) = glass_rim_overlay(s, "services-filter-box", 9.0) {
            box_el = box_el.child(rim);
        }
    }

    let mut root = el()
        .key("services-filter-overlay")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .transition(Transition::none());
    if open {
        root = root.child(
            el().key("services-filter-backdrop")
                .transition(Transition::none())
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .on_press(|st: &mut TearState| {
                    st.close_menu(Menu::ServicesFilter);
                }),
        );
    }
    Some(root.child(box_el))
}

pub fn services_view(s: &TearState) -> El {
    let query = s.services_query.text.trim().to_lowercase();

    let show_defender = {
        let matches_filter = match s.services_filter {
            ServicesFilterOption::All => true,
            ServicesFilterOption::Disabled => s.defender_disabled,
            ServicesFilterOption::Active => !s.defender_disabled,
            ServicesFilterOption::Partial => false,
        };
        matches_filter
            && (query.is_empty()
                || DEFENDER_TITLE.to_lowercase().contains(&query)
                || DEFENDER_DESC.to_lowercase().contains(&query))
    };

    let mut visible_categories: Vec<(&ServiceCategory, Vec<&ServiceSubgroup>)> = Vec::new();
    for cat in SERVICE_CATEGORIES {
        let cat_matches_query = query.is_empty() || cat.title.to_lowercase().contains(&query);
        let subs: Vec<&ServiceSubgroup> = cat
            .subgroups
            .iter()
            .filter(|sub| {
                let (state, _, _) = s.service_group_state(sub);
                match s.services_filter {
                    ServicesFilterOption::All => {}
                    ServicesFilterOption::Disabled => {
                        if state != SubgroupState::Disabled {
                            return false;
                        }
                    }
                    ServicesFilterOption::Partial => {
                        if state != SubgroupState::Partial {
                            return false;
                        }
                    }
                    ServicesFilterOption::Active => {
                        if state != SubgroupState::Active {
                            return false;
                        }
                    }
                }
                if cat_matches_query {
                    return true;
                }
                sub.title.to_lowercase().contains(&query)
                    || sub.description.to_lowercase().contains(&query)
                    || sub.units.iter().any(|u| {
                        u.display_name.to_lowercase().contains(&query)
                            || u.service_name.to_lowercase().contains(&query)
                    })
            })
            .collect();

        if !subs.is_empty() {
            visible_categories.push((cat, subs));
        }
    }

    let mut content = col()
        .key("services-view")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .px(18.0)
        .pt(62.0)
        .pb(18.0)
        .gap(11.0);

    if show_defender {
        content = content.child(defender_card(s));
    }

    for (cat, visible_subs) in &visible_categories {
        content = content.child(category_card(s, cat, visible_subs));
    }

    if !show_defender && visible_categories.is_empty() {
        content = content.child(
            tear_card(s, "services-empty")
                .w_full()
                .py(44.0)
                .px(20.0)
                .gap(10.0)
                .center()
                .child(
                    text("No services matching the current filter.")
                        .font(theme::FONT_CONTROL)
                        .color(theme::TEXT_DIM),
                )
                .child(morph_button(
                    "services-clear-filter",
                    "Reset filter",
                    None,
                    false,
                    28.0,
                    false,
                    None,
                    MorphPhase::Idle,
                    |st, _| {
                        st.services_query.clear();
                        st.services_filter = ServicesFilterOption::All;
                    },
                    glass_hover_rim(s, "services-clear-filter"),
                            None,
                )),
        );
    }

    content
}

fn defender_card(s: &TearState) -> El {
    let charge = s.defender_charge;

    let mut right = row().gap(0.0).center_y().shrink_by(0.0);
    if let Some(badge_clip) = status_badge_clip(s, "defender") {
        right = right.child(badge_clip);
    }
    right = right.child(tear_switch(
        s,
        "service-defender-switch",
        s.defender_disabled,
        "Toggle Disable Defender",
        |st, next, _| st.toggle_defender(next),
    ));

    // Every flow child is keyed and transition-free, so nothing can ghost over its neighbour
    // when the badge, the switch or the banner changes.
    let head = row()
        .key("defender-head")
        .transition(Transition::none())
        .w_full()
        .center_y()
        .justify_between()
        .gap(12.0)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .shrink()
                .min_w(0.0)
                .child(icons::general_glass_icon_colored_glow(
                    GeneralIconKind::Shield,
                    24.0,
                    [255, 118, 124],
                    crate::shaders::srgb_u8_f32(239, 68, 68),
                    s.defender_icon_glow,
                ))
                .child(
                    text(DEFENDER_TITLE)
                        .font(theme::font_sans(14.5, 600.0))
                        .color(Color::WHITE.alpha(0.94))
                        .truncate(),
                ),
        )
        .child(right);

    let warning = row()
        .key("defender-warning")
        .transition(Transition::none())
        .gap(8.0)
        .center_y()
        .pt(1.0)
        .child(icons::red_warning_icon(17.0))
        .child(
            text(DEFENDER_WARNING)
                .font(theme::FONT_CAPTION)
                .color(theme::TEXT_DIM),
        );

    let mut body = col()
        .key("defender-body")
        .transition(Transition::none())
        .w_full()
        .gap(11.0)
        .child(head)
        .child(
            crate::ui::inset_divider(0.0, 0.075)
                .key("defender-divider")
                .transition(Transition::none()),
        )
        .child(
            text(DEFENDER_DESC)
                .key("defender-desc")
                .transition(Transition::none())
                .w_full()
                .font(theme::font_sans(12.5, 400.0).lh(19.0))
                .color(Color::WHITE.alpha(0.58))
                .wrap(),
        )
        .child(warning);
    if s.live.defender_blocked {
        body = body.child(tamper_banner(s));
    }

    tear_card(s, "service-disable-defender")
        .w_full()
        .padding(16.0)
        .child(
            el().key("defender-dither-bg")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .shader(featured_dither_shader(
                    FeaturedAccent::Crimson,
                    charge,
                    s.defender_sweeps_packed(),
                )),
        )
        .child(body)
}

/// Shown when Tamper Protection stopped Tear from turning Defender off.
fn tamper_banner(s: &TearState) -> El {
    row()
        .key("defender-tamper-banner")
        .transition(Transition::none())
        .w_full()
        .px(12.0)
        .py(9.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .radius(8.0)
        .fill(theme::ACCENT_DANGER.alpha(0.08))
        .border(1.0, theme::ACCENT_DANGER.alpha(0.22))
        .child(
            text("Tamper Protection is on. Turn it off in Windows Security, then try again.")
                .font(theme::FONT_CONTROL)
                .color(Color::WHITE.alpha(0.78))
                .shrink()
                .min_w(0.0)
                .wrap(),
        )
        .child(morph_button_noblur(
            "defender-open-security",
            "Open Security Settings",
            None,
            false,
            26.0,
            false,
            None,
            MorphPhase::Idle,
            |st, _| st.open_security_settings(),
            glass_hover_rim(s, "defender-open-security"),
            None,
        ).px(11.0))
}

/// The short remark after a unit's name, and whether it is a warning.
fn unit_remark(s: &TearState, unit: &WindowsServiceUnit) -> Option<(&'static str, bool)> {
    match s.live.unit_notes.get(unit.id) {
        Some(UnitNote::Missing) => Some(("Not installed", false)),
        Some(UnitNote::Protected) => Some(("Protected by Windows", false)),
        Some(UnitNote::Reenabled) => Some(("Re-enabled by Windows", true)),
        None => None,
    }
}

fn category_card(
    s: &TearState,
    cat: &ServiceCategory,
    visible_subs: &[&ServiceSubgroup],
) -> El {
    let (disabled_in_cat, total_units) = s.category_counts(cat);
    let all_disabled = total_units > 0 && disabled_in_cat == total_units;
    let cat_id = cat.id;

    let header = row()
        .key(format!("cat-head-{}", cat.title))
        .w_full()
        .h(46.0)
        .px(16.0)
        .center_y()
        .justify_between()
        .gap(12.0)
        .fill(Color::WHITE.alpha(0.015))
        .child(
            row()
                .gap(9.0)
                .center_y()
                .shrink()
                .min_w(0.0)
                .child(icons::general_glass_icon_colored_glow(
                    match cat.id {
                        ServiceCategoryId::UserFeatures => GeneralIconKind::Gear,
                        ServiceCategoryId::Connectivity => GeneralIconKind::Gps,
                        ServiceCategoryId::HardwareDisplay => GeneralIconKind::Cpu,
                        ServiceCategoryId::WindowsServices => GeneralIconKind::Folder,
                    },
                    20.0,
                    [148, 212, 255],
                    crate::shaders::srgb_u8_f32(82, 168, 255),
                    s.service_cat_glows.get(cat.title).copied().unwrap_or(0.0),
                ))
                .child(
                    text(cat.title)
                        .font(theme::FONT_CARD_TITLE)
                        .color(theme::TEXT_TITLE)
                        .truncate(),
                )
                .child(
                    text(format!("{disabled_in_cat}/{total_units} disabled"))
                        .font(theme::font_tnum(12.0, 400.0))
                        .color(theme::TEXT_SUBTLE),
                ),
        )
        .child(tear_switch(
            s,
            format!("cat-switch-{}", cat.title),
            all_disabled,
            format!("Toggle all {} services", cat.title),
            move |st, next, _| st.toggle_service_category(cat_id, next),
        ));

    let mut body = col().key("cat-subgroups").w_full();
    for (idx, sub) in visible_subs.iter().enumerate() {
        let is_last = idx + 1 == visible_subs.len();
        body = body.child(subgroup_row(s, sub, is_last));
    }

    tear_card(s, format!("service-category-{}", cat.title))
        .w_full()
        .child(header)
        .child(crate::ui::inset_divider(16.0, 0.07))
        .child(body)
}

fn status_badge_clip(s: &TearState, key: &str) -> Option<El> {
    let anim = s.service_badge_anims.get(key)?;
    let t = anim.t;
    if t <= 0.0005 {
        return None;
    }
    let is_partial = anim.last_is_partial;
    let badge_w = if is_partial { 86.0 } else { 68.0 };
    let slide_x = (1.0 - t) * badge_w;
    let alpha = (t * t).clamp(0.0, 1.0);
    let base_color = if anim.last_is_danger {
        theme::ACCENT_DANGER
    } else if is_partial {
        theme::ACCENT_PARTIAL
    } else {
        theme::ACCENT_DISABLED_OK
    };
    let text_color = Color {
        r: base_color.r,
        g: base_color.g,
        b: base_color.b,
        a: base_color.a * alpha,
    };
    Some(
        el()
            .key(format!("badge-clip-{key}"))
            .w(badge_w)
            .h(20.0)
            .shrink_by(0.0)
            .clip_rounded(0.0)
            .transition(Transition::none())
            .child(
                row()
                    .w(badge_w)
                    .h(20.0)
                    .pr(10.0)
                    .center_y()
                    .justify_end()
                    .absolute(slide_x, 0.0)
                    .transition(Transition::none())
                    .child(
                        text(anim.last_text.clone())
                            .font(theme::FONT_STATUS_BOLD)
                            .color(text_color)
                            .transition(Transition::none()),
                    ),
            ),
    )
}

fn subgroup_row(s: &TearState, sub: &ServiceSubgroup, is_last: bool) -> El {
    let (state, _disabled_count, _total_count) = s.service_group_state(sub);
    let unavailable = state == SubgroupState::Unavailable;
    let expanded = !unavailable && s.expanded_subgroups.contains(sub.id);
    let sub_id = sub.id;

    let rev_t = s
        .subgroup_reveals
        .get(sub.id)
        .map_or(if expanded { 1.0 } else { 0.0 }, |r| r.t);

    let chevron = if unavailable {
        el().size(13.5, 13.5).shrink_by(0.0)
    } else {
        el().pt(2.5)
            .shrink_by(0.0)
            .child(
                icons::icon_el(
                    icons::chevron_right(Color::WHITE.alpha(0.38 + (0.72 - 0.38) * rev_t)),
                    13.5,
                )
                .rotate(std::f32::consts::FRAC_PI_2 * rev_t),
            )
    };

    let mut text_col = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(3.0)
        .child(
            text(sub.title)
                .font(theme::font_sans(13.5, 500.0).lh(17.0).tracking(-0.14))
                .color(Color::WHITE.alpha(0.90)),
        )
        .child(
            text(sub.description)
                .font(theme::font_sans(12.0, 400.0).lh(17.5))
                .color(Color::WHITE.alpha(0.48))
                .wrap(),
        );

    if let Some(reason) = sub.unavailable_reason {
        text_col = text_col.child(
            text(reason)
                .pt(1.0)
                .font(theme::FONT_CAPTION)
                .color(Color::WHITE.alpha(0.34))
                .wrap(),
        );
    }

    let mut right_controls = row().gap(0.0).center_y().shrink_by(0.0);
    if unavailable {
        right_controls = right_controls.child(
            text("Not installed")
                .font(theme::FONT_CONTROL)
                .color(Color::WHITE.alpha(0.40)),
        );
    } else {
        if let Some(badge_clip) = status_badge_clip(s, sub.id) {
            right_controls = right_controls.child(badge_clip);
        }

        right_controls = right_controls.child(tear_switch(
            s,
            format!("service-switch-{sub_id}"),
            state == SubgroupState::Disabled,
            format!("Toggle {}", sub.title),
            move |st, next, _| st.toggle_service_subgroup(sub_id, next),
        ));
    }

    let mut head_row = row()
        .key(format!("sub-head-{sub_id}"))
        .w_full()
        .px(16.0)
        .py(13.0)
        .center_y()
        .justify_between()
        .gap(14.0)
        .child(
            row()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .items_start()
                .gap(9.0)
                .child(chevron)
                .child(text_col),
        )
        .child(right_controls);

    if unavailable {
        head_row = head_row.opacity(0.68);
    } else {
        head_row = head_row
            .cursor(Cursor::Pointer)
            .hover_fill(Color::WHITE.alpha(0.022))
            .on_press(move |st: &mut TearState| {
                st.toggle_service_subgroup_expand(sub_id);
            });
    }

    let mut group_col = col()
        .key(format!("service-subgroup-{sub_id}"))
        .w_full()
        .child(head_row);

    let rows = sub.units.len().div_ceil(2);
    let warnings: Vec<&WindowsServiceUnit> =
        sub.units.iter().filter(|u| service_warning(u.id).is_some()).collect();
    let warnings_h = warnings.len() as f32 * (9.0 + 14.0);
    let full_h = 1.0 + 22.0 + (rows as f32) * 20.0 + (rows.saturating_sub(1) as f32) * 9.0 + warnings_h;

    if rev_t > 0.001 {
        let mut units_grid = col()
            .key(format!("sub-units-{sub_id}"))
            .w_full()
            .pl(38.0)
            .pr(16.0)
            .py(11.0)
            .gap(9.0)
            .fill(Color::WHITE.alpha(0.014));

        for pair in sub.units.chunks(2) {
            let mut pair_row = row().w_full().gap(16.0).center_y();
            for unit in pair {
                let unit_disabled = s.disabled_units.contains(unit.id);
                let uid = unit.id;

                let cell = row()
                    .key(format!("unit-{uid}"))
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .h(20.0)
                    .shrink_by(0.0)
                    .py(2.0)
                    .gap(9.0)
                    .center_y()
                    .cursor(Cursor::Pointer)
                    .on_press(move |st: &mut TearState| {
                        st.toggle_service_unit(uid, !unit_disabled);
                    })
                    .child(tear_checkbox(
                        format!("unit-check-{uid}"),
                        unit_disabled,
                        false,
                        format!("Disable {}", unit.display_name),
                        move |st, _| st.toggle_service_unit(uid, !unit_disabled),
                    ))
                    .child(
                        row()
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0)
                            .gap(6.0)
                            .items_baseline()
                            .child(
                                text(unit.display_name)
                                    .font(theme::FONT_CONTROL)
                                    .color(if unit_disabled {
                                        Color::WHITE.alpha(0.88)
                                    } else {
                                        Color::WHITE.alpha(0.66)
                                    })
                                    .truncate(),
                            )
                            .child(match unit_remark(s, unit) {
                                Some((remark, warn)) => text(remark)
                                    .font(theme::FONT_MICRO)
                                    .color(if warn { theme::ACCENT_PARTIAL } else { Color::WHITE.alpha(0.42) })
                                    .shrink_by(0.0),
                                None => text(unit.service_name)
                                    .font(theme::FONT_MICRO)
                                    .color(Color::WHITE.alpha(0.34))
                                    .truncate(),
                            }),
                    );
                pair_row = pair_row.child(cell);
            }
            if pair.len() == 1 {
                pair_row = pair_row.child(el().grow(1.0).shrink().min_w(0.0));
            }
            units_grid = units_grid.child(pair_row);
        }
        for unit in warnings {
            units_grid = units_grid.child(
                row()
                    .key(format!("unit-warning-{}", unit.id))
                    .w_full()
                    .h(14.0)
                    .shrink_by(0.0)
                    .gap(7.0)
                    .center_y()
                    .child(icons::icon_el(icons::alert_triangle(theme::ACCENT_PARTIAL), 12.0))
                    .child(
                        text(format!("{}: {}", unit.display_name, service_warning(unit.id).unwrap_or_default()))
                            .font(theme::FONT_MICRO)
                            .color(Color::WHITE.alpha(0.46))
                            .truncate(),
                    ),
            );
        }

        group_col = group_col.child(
            col()
                .w_full()
                .h(full_h * rev_t)
                .shrink_by(0.0)
                .clip_rounded(0.0)
                .child(crate::ui::inset_divider(16.0, 0.05))
                .child(units_grid.h(full_h).shrink_by(0.0)),
        );
    }

    if !is_last {
        group_col = group_col.child(crate::ui::inset_divider(16.0, 0.055));
    }

    group_col
}
