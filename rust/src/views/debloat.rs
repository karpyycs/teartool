//! Debloating view: floating frosted toolbar with per-option sort icons,
//! segmented Desktop/Store switch, Auto Debloat + living crimson Uninstall
//! buttons with muted count & GPU spinner, and 18 bespoke vector brand icons.

use rune::tok::motion;
use rune::{BackdropBlur, Color, Cursor, El, PointerEvent, ScrollSpec, Transition, Tx, col, el, row, text};

use crate::data::debloat_apps::{
    AppCategory, DebloatSortOption, InstalledApp, format_app_size,
};
use crate::icons;
use crate::shaders::AmbientTone;
use crate::state::{Menu, TearState};
use crate::sys::audio::SoundCue;
use crate::sys::startup_win::StartupEntry;
use crate::theme;
use crate::ui::{
    ButtonSurface, GlassTrackingExt, MorphPhase, frosted_icon_button, frosted_search_bar, glass_hover_rim,
    glass_rim_overlay, morph_button, morph_button_noblur, morph_button_styled, tear_card, tear_checkbox,
    tear_switch,
};

pub fn debloat_toolbar(s: &TearState) -> El {
    let search = frosted_search_bar(
        s,
        "debloat-search",
        &s.debloat_query,
        "Search apps…",
        |st| &mut st.debloat_query,
        |st, _| st.debloat_query.clear(),
    );

    let sort_animating = s.debloat_sort_open || s.debloat_sort_reveal.t > 0.001;
    let mut sort_trigger = if sort_animating {
        el()
            .key("debloat-sort-wrap")
            .w(148.0)
            .h(34.0)
            .shrink_by(0.0)
            .no_window_drag()
            .on_layout(|st: &mut TearState, rect| {
                st.debloat_sort_anchor = rect;
            })
    } else {
        el()
            .key("debloat-sort-wrap")
            .w(148.0)
            .h(34.0)
            .shrink_by(0.0)
            .no_window_drag()
            .on_layout(|st: &mut TearState, rect| {
                st.debloat_sort_anchor = rect;
            })
            .child(
                col()
                    .key("debloat-sort-closed")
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
                    .child(debloat_sort_trigger(s, 0.0))
                    .attach_glass_tracking("debloat-sort-closed"),
            )
    };
    if let Some(rim) = glass_rim_overlay(s, "debloat-sort-closed", 9.0) {
        sort_trigger = sort_trigger.child(rim);
    }

    let refreshing = s.is_debloat_refreshing();
    let refresh_btn = frosted_icon_button(
        "debloat-refresh-button",
        "Refresh installed apps",
        icons::rotate_cw(Color::WHITE.alpha(if refreshing { 0.95 } else { 0.68 })),
        refreshing,
        |st, _| st.trigger_debloat_refresh(),
        glass_hover_rim(s, "debloat-refresh-button"),
    );

    row()
        .key("debloat-toolbar")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .pl(18.0)
        .pr(10.0)
        .gap(8.0)
        .center_y()
        .child(search)
        .child(sort_trigger)
        .child(refresh_btn)
}

fn debloat_sort_trigger(s: &TearState, t: f32) -> El {
    row()
        .key("debloat-sort-button")
        .role("button")
        .label("Sort installed apps")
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
            st.toggle_menu(Menu::DebloatSort);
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
                    text(s.debloat_sort.label())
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

pub fn debloat_sort_overlay(s: &TearState) -> Option<El> {
    let open = s.debloat_sort_open;
    let rev_t = s.debloat_sort_reveal.t;
    if !open && rev_t <= 0.001 {
        return None;
    }
    let [ax, ay, _aw, _ah] = s.debloat_sort_anchor;

    let t_clamped = rev_t.clamp(0.0, 1.0);
    let border_a = 0.09 + (0.13 - 0.09) * t_clamped;
    let border_c = Color::WHITE.alpha(border_a);
    let hover_border_c = if open {
        Color::WHITE.alpha(0.13)
    } else {
        Color::WHITE.alpha(0.14)
    };

    let trigger = debloat_sort_trigger(s, t_clamped);

    const OPTIONS_H: f32 = 8.0 + 5.0 * 31.0;
    const FULL_H: f32 = 1.0 + OPTIONS_H;
    let overshoot_px = (rev_t - 1.0).max(0.0) * 80.0;
    let drawer_h = FULL_H * t_clamped + overshoot_px;
    let mut options = col().key("debloat-sort-options").py(4.0).h(OPTIONS_H).shrink_by(0.0);
    for opt in DebloatSortOption::ALL {
        let active = s.debloat_sort == opt;
        let icon_color = if active {
            Color::WHITE
        } else {
            Color::WHITE.alpha(0.46)
        };
        let pid = opt;
        let mut row_el = row()
            .key(format!("dsort-{}", opt.label()))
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
                st.debloat_body_gen = st.debloat_body_gen.wrapping_add(1);
                st.debloat_sort = pid;
                st.close_menu(Menu::DebloatSort);
            })
            .child(
                row()
                    .gap(9.0)
                    .center_y()
                    .min_w(0.0)
                    .child(
                        icons::icon_el(icons::debloat_sort_icon(opt, icon_color), 14.5)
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
            row_el = row_el.child(icons::icon_el(icons::check(Color::WHITE), 12.0));
        }
        options = options.child(row_el);
    }

    let divider = crate::ui::inset_divider(10.0, 0.075).key("debloat-sort-divider");
    let drawer_content = col()
        .key("debloat-sort-drawer-content")
        .w_full()
        .h(FULL_H)
        .absolute(0.0, 0.0)
        .child(divider)
        .child(options);

    let drawer = el()
        .key("debloat-sort-drawer")
        .w_full()
        .h(drawer_h)
        .shrink_by(0.0)
        .clip_rounded(0.0)
        .child(drawer_content);

    let box_h = 34.0 + drawer_h;
    let mut box_el = col()
        .key("debloat-sort-box")
        .transition(Transition::none())
        .mount_whole()
        .pin(Some(ax - theme::SIDEBAR_W), Some(ay), None, None)
        .w(148.0)
        .h(box_h)
        .radius(9.0)
        .clip_rounded(9.0)
        .fill(Color::srgba_u8(16, 16, 16, 168))
        .backdrop_blur(BackdropBlur::new(12.0))
        .border(1.0, border_c)
        .hover_border(hover_border_c)
        .on_hover_change({
            let k = "debloat-sort-box".to_string();
            move |st: &mut TearState, inside: bool, _tx: &mut Tx| st.set_glass_hover(&k, inside)
        })
        .on_pointer_move_local({
            let k = "debloat-sort-box".to_string();
            move |st: &mut TearState, p: PointerEvent, _tx: &mut Tx| {
                st.set_glass_pointer_event(&k, p)
            }
        })
        .child(trigger)
        .child(drawer);
    if let Some(shadow) = crate::ui::dropdown_shadow(&s.debloat_sort_reveal, 20.0, 0.68) {
        box_el = box_el.box_shadow(shadow);
    }
    if !s.debloat_sort_reveal.active {
        if let Some(rim) = glass_rim_overlay(s, "debloat-sort-box", 9.0) {
            box_el = box_el.child(rim);
        }
    }

    let mut root = el()
        .key("debloat-sort-overlay")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .transition(Transition::none());
    if open {
        root = root.child(
            el().key("debloat-sort-backdrop")
                .transition(Transition::none())
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .on_press(|st: &mut TearState| {
                    st.close_menu(Menu::DebloatSort);
                }),
        );
    }
    Some(root.child(box_el))
}

/// Startup apps: a switch per row, nothing to select or uninstall.
fn startup_table(s: &TearState) -> El {
    let query = s.debloat_query.text.trim().to_lowercase();
    let mut entries: Vec<&StartupEntry> =
        s.live.startup.iter().filter(|e| query.is_empty() || e.name.to_lowercase().contains(&query)).collect();
    // The worker sends them by name; only the reverse order means anything else here.
    if s.debloat_sort == DebloatSortOption::NameDesc {
        entries.reverse();
    }
    let mut table = tear_card(s, "debloat-table").w_full();
    if entries.is_empty() {
        let msg = if query.is_empty() {
            "No apps start with Windows.".to_string()
        } else {
            format!("No startup apps matching \"{}\"", s.debloat_query.text.trim())
        };
        return table.child(
            el().key("startup-empty")
                .w_full()
                .py(44.0)
                .center()
                .child(text(msg).font(theme::FONT_CONTROL).color(theme::TEXT_DIM)),
        );
    }
    for (idx, entry) in entries.iter().enumerate() {
        if idx > 0 {
            table = table.child(crate::ui::inset_divider(14.0, 0.05));
        }
        let mut name_row = row().gap(6.0).center_y().min_w(0.0).child(
            text(entry.name.clone())
                .font(theme::FONT_ROW_TITLE)
                .color(Color::WHITE.alpha(if entry.enabled { 0.90 } else { 0.52 }))
                .truncate(),
        );
        if entry.machine && s.live.limited {
            name_row = name_row.child(icons::icon_el(icons::lock(Color::WHITE.alpha(0.42)), 12.0));
        }
        let id = entry.id.clone();
        table = table.child(
            row()
                .key(format!("startup-row-{}", entry.id))
                .w_full()
                .h(52.0)
                .px(14.0)
                .gap(12.0)
                .center_y()
                .child(icons::app_icon(s.debloat_icons.get(&entry.id)))
                .child(
                    col().grow(1.0).shrink().min_w(0.0).gap(2.0).child(name_row).child(
                        text(entry.command.clone())
                            .font(theme::FONT_MICRO)
                            .color(Color::WHITE.alpha(0.38))
                            .truncate(),
                    ),
                )
                .child(tear_switch(
                    s,
                    format!("startup-switch-{}", entry.id),
                    entry.enabled,
                    format!("Start {} with Windows", entry.name),
                    move |st, _, _| st.toggle_startup(&id),
                )),
        );
    }
    table
}

pub fn debloat_view(s: &TearState) -> El {
    let desktop_count = s
        .debloat_apps
        .iter()
        .filter(|a| a.category == AppCategory::Desktop)
        .count();
    let store_count = s
        .debloat_apps
        .iter()
        .filter(|a| a.category == AppCategory::Store)
        .count();

    let query = s.debloat_query.text.trim().to_lowercase();
    let mut visible: Vec<&InstalledApp> = s
        .debloat_apps
        .iter()
        .filter(|app| {
            if app.category != s.debloat_category {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            app.name.to_lowercase().contains(&query) || app.version.to_lowercase().contains(&query)
        })
        .collect();

    match s.debloat_sort {
        DebloatSortOption::NameAsc => visible.sort_by(|a, b| a.name .cmp(&b.name)),
        DebloatSortOption::NameDesc => visible.sort_by(|a, b| b.name.cmp(&a.name)),
        DebloatSortOption::SizeDesc => visible.sort_by(|a, b| {
            b.size_mb
                .unwrap_or(-1.0)
                .total_cmp(&a.size_mb.unwrap_or(-1.0))
                .then_with(|| a.name .cmp(&b.name))
        }),
        DebloatSortOption::SizeAsc => visible.sort_by(|a, b| {
            a.size_mb
                .unwrap_or(f32::INFINITY)
                .total_cmp(&b.size_mb.unwrap_or(f32::INFINITY))
                .then_with(|| a.name .cmp(&b.name))
        }),
        DebloatSortOption::DateDesc => visible.sort_by(|a, b| {
            b.installed_on
                .as_deref()
                .unwrap_or("")
                .cmp(a.installed_on.as_deref().unwrap_or(""))
                .then_with(|| a.name .cmp(&b.name))
        }),
    }

    let selected_in_cat: Vec<&InstalledApp> = s
        .debloat_apps
        .iter()
        .filter(|a| a.category == s.debloat_category && s.debloat_selected.contains(&a.id))
        .collect();
    let selected_count = selected_in_cat.len();
    let selected_mb: f32 = selected_in_cat
        .iter()
        .map(|a| a.size_mb.unwrap_or(0.0))
        .sum();

    let selected_visible = visible
        .iter()
        .filter(|a| s.debloat_selected.contains(&a.id))
        .count();
    let all_visible_selected = !visible.is_empty() && selected_visible == visible.len();
    let some_visible_selected = selected_visible > 0 && selected_visible < visible.len();

    let mut controls_row = row()
        .key("debloat-controls")
        .w_full()
        .h(43.0)
        .pb(11.0)
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(segmented_category_tabs(
            s,
            s.debloat_category,
            desktop_count,
            store_count,
        ));
    if s.debloat_category == AppCategory::Startup {
        return debloat_page(controls_row, startup_table(s));
    }
    controls_row = controls_row.child(action_buttons(s, selected_count));

    let visible_ids: Vec<String> = visible.iter().map(|a| a.id.clone()).collect();
    let mut name_header_left = row()
        .key("name-col")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(8.0)
        .center_y()
        .child(
            el().key("sort-name-col")
                .cursor(Cursor::Pointer)
                .on_press(|st: &mut TearState| {
                    st.debloat_body_gen = st.debloat_body_gen.wrapping_add(1);
                    st.debloat_sort = if st.debloat_sort == DebloatSortOption::NameAsc {
                        DebloatSortOption::NameDesc
                    } else {
                        DebloatSortOption::NameAsc
                    };
                })
                .child(
                    text("Name")
                        .font(theme::FONT_CAPTION)
                        .color(Color::WHITE.alpha(0.54)),
                ),
        );

    if selected_count > 0 {
        let mut summary = row()
            .key("sel-summary")
            .gap(6.0)
            .center_y()
            .child(text("·").font(theme::FONT_MICRO).color(Color::WHITE.alpha(0.22)))
            .child(
                text(format!("{selected_count} selected"))
                    .font(theme::font_tnum(11.0, 500.0))
                    .color(Color::WHITE.alpha(0.80)),
            );
        if selected_mb > 0.0 {
            summary = summary
                .child(text("·").font(theme::FONT_MICRO).color(Color::WHITE.alpha(0.22)))
                .child(
                    text(format_app_size(Some(selected_mb)))
                        .font(theme::FONT_MICRO)
                        .color(Color::WHITE.alpha(0.48)),
                );
        }
        summary = summary
            .child(text("·").font(theme::FONT_MICRO).color(Color::WHITE.alpha(0.22)))
            .child(
                el().key("clear-sel")
                    .cursor(Cursor::Pointer)
                    .on_press(|st: &mut TearState| {
                        st.debloat_body_gen = st.debloat_body_gen.wrapping_add(1);
                        let cat = st.debloat_category;
                        let remove_ids: Vec<String> = st
                            .debloat_apps
                            .iter()
                            .filter(|a| a.category == cat)
                            .map(|a| a.id.clone())
                            .collect();
                        for id in &remove_ids {
                            st.debloat_selected.remove(id);
                        }
                    })
                    .child(
                        text("Clear")
                            .font(theme::FONT_MICRO)
                            .color(Color::WHITE.alpha(0.54)),
                    ),
            );
        name_header_left = name_header_left.child(summary);
    }

    let table_header = row()
        .key("debloat-table-header")
        .w_full()
        .h(38.0)
        .px(14.0)
        .gap(12.0)
        .center_y()
        .fill(Color::WHITE.alpha(0.015))
        .child(tear_checkbox(
            "debloat-select-all",
            all_visible_selected,
            some_visible_selected,
            "Select all visible apps",
            move |st, _| {
                st.debloat_body_gen = st.debloat_body_gen.wrapping_add(1);
                if all_visible_selected {
                    for id in &visible_ids {
                        st.debloat_selected.remove(id);
                    }
                } else {
                    for id in &visible_ids {
                        st.debloat_selected.insert(id.clone());
                    }
                }
            },
        ))
        .child(name_header_left)
        .child(
            row()
                .key("sort-size-col")
                .w(84.0)
                .shrink_by(0.0)
                .justify_end()
                .cursor(Cursor::Pointer)
                .on_press(|st: &mut TearState| {
                    st.debloat_body_gen = st.debloat_body_gen.wrapping_add(1);
                    st.debloat_sort = if st.debloat_sort == DebloatSortOption::SizeDesc {
                        DebloatSortOption::SizeAsc
                    } else {
                        DebloatSortOption::SizeDesc
                    };
                })
                .child(
                    text("Size")
                        .font(theme::FONT_CAPTION)
                        .color(Color::WHITE.alpha(0.54)),
                ),
        )
        .child(
            row()
                .key("sort-date-col")
                .w(86.0)
                .shrink_by(0.0)
                .justify_end()
                .cursor(Cursor::Pointer)
                .on_press(|st: &mut TearState| {
                    st.debloat_body_gen = st.debloat_body_gen.wrapping_add(1);
                    st.debloat_sort = DebloatSortOption::DateDesc;
                })
                .child(
                    text("Installed On")
                        .font(theme::FONT_CAPTION)
                        .color(Color::WHITE.alpha(0.54)),
                ),
        );

    let mut rows_col = col()
        .key("debloat-rows")
        .w_full()
        .opacity(if s.is_debloat_refreshing() { 0.45 } else { 1.0 });

    for (idx, app) in visible.iter().enumerate() {
        let selected = s.debloat_selected.contains(&app.id);
        let app_id = app.id.clone();
        let is_last = idx + 1 == visible.len();

        let mut meta = row()
            .gap(5.0)
            .center_y()
            .child(
                text(app.version.clone())
                    .font(theme::FONT_MICRO)
                    .color(Color::WHITE.alpha(0.38)),
            );
        if app.recommended_bloat {
            meta = meta
                .child(text("·").font(theme::FONT_MICRO).color(Color::WHITE.alpha(0.22)))
                .child(
                    text("Safe to remove")
                        .font(theme::FONT_MICRO)
                        .color(Color::WHITE.alpha(0.58)),
                );
        }

        let row_el = row()
            .key(format!("debloat-row-{app_id}"))
            .w_full()
            .h(52.0)
            .px(14.0)
            .gap(12.0)
            .center_y()
            .cursor(Cursor::Pointer)
            .fill(if selected {
                Color::WHITE.alpha(0.048)
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(if selected {
                Color::WHITE.alpha(0.068)
            } else {
                Color::WHITE.alpha(0.025)
            })
            .on_press({
                let press_id = app_id.clone();
                move |st: &mut TearState| {
                    st.debloat_body_gen = st.debloat_body_gen.wrapping_add(1);
                    if st.debloat_selected.contains(&press_id) {
                        st.debloat_selected.remove(&press_id);
                    } else {
                        st.debloat_selected.insert(press_id.clone());
                    }
                }
            })
            .child(tear_checkbox(
                format!("debloat-check-{app_id}"),
                selected,
                false,
                format!("Select {}", app.name),
                {
                    let check_id = app_id.clone();
                    move |st, _| {
                        if st.debloat_selected.contains(&check_id) {
                            st.debloat_selected.remove(&check_id);
                        } else {
                            st.debloat_selected.insert(check_id.clone());
                        }
                    }
                },
            ))
            .child(icons::app_icon(s.debloat_icons.get(&app.id)))
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text(app.name.clone())
                            .font(theme::FONT_ROW_TITLE)
                            .color(if selected {
                                Color::WHITE
                            } else {
                                Color::WHITE.alpha(0.90)
                            })
                            .truncate(),
                    )
                    .child(meta),
            )
            .child(
                row()
                    .w(84.0)
                    .shrink_by(0.0)
                    .justify_end()
                    .child(
                        text(format_app_size(app.size_mb))
                            .font(theme::font_tnum(12.0, 400.0))
                            .color(Color::WHITE.alpha(if selected { 0.78 } else { 0.56 })),
                    ),
            )
            .child(
                row()
                    .w(86.0)
                    .shrink_by(0.0)
                    .justify_end()
                    .child(
                        text(app.installed_on.clone().unwrap_or_else(|| "Unknown".to_string()))
                            .font(theme::font_tnum(12.0, 400.0))
                            .color(Color::WHITE.alpha(0.42)),
                    ),
            );

        rows_col = rows_col.child(row_el);
        if !is_last {
            rows_col = rows_col.child(crate::ui::inset_divider(14.0, 0.05));
        }
    }

    if visible.is_empty() {
        let cat_name = match s.debloat_category {
            AppCategory::Desktop => "desktop",
            AppCategory::Store => "store",
            AppCategory::Startup => "startup",
        };
        let has_query = !query.is_empty();
        let msg = if has_query {
            format!(
                "No {cat_name} apps matching \"{}\"",
                s.debloat_query.text.trim()
            )
        } else if s.debloat_loading {
            "Scanning installed apps…".to_string()
        } else {
            format!("All {cat_name} apps have been removed.")
        };

        rows_col = rows_col.child(
            col()
                .key("debloat-empty")
                .w_full()
                .py(44.0)
                .px(20.0)
                .gap(10.0)
                .center()
                .child(
                    text(msg)
                        .font(theme::FONT_CONTROL)
                        .color(theme::TEXT_DIM),
                )
                .child(morph_button(
                    "debloat-empty-btn",
                    if has_query { "Clear search" } else { "Restore list" },
                    None,
                    false,
                    28.0,
                    false,
                    None,
                    MorphPhase::Idle,
                    move |st, _| {
                        st.debloat_body_gen = st.debloat_body_gen.wrapping_add(1);
                        if has_query {
                            st.debloat_query.clear();
                        } else {
                            st.restore_debloat_apps();
                        }
                    },
                    glass_hover_rim(s, "debloat-empty-btn"),
                            None,
                )),
        );
    }

    let table_card = tear_card(s, "debloat-table")
        .w_full()
        .child(table_header)
        .child(crate::ui::inset_divider(14.0, 0.07))
        .child(rows_col);

    debloat_page(controls_row, table_card)
}

fn debloat_page(controls_row: El, table_card: El) -> El {
    col()
        .key("debloat-view")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .px(18.0)
        .pt(62.0)
        .pb(18.0)
        .child(controls_row)
        .child(table_card)
}

fn segmented_category_tabs(s: &TearState, active: AppCategory, desktop_count: usize, store_count: usize) -> El {
    let tab_w = 112.0;
    let pad = 3.0;
    let indicator_x = match active {
        AppCategory::Desktop => pad,
        AppCategory::Store => pad + tab_w,
        AppCategory::Startup => pad + tab_w * 2.0,
    };

    let tab = |key: &'static str, label: &'static str, count: usize, cat: AppCategory| {
        let is_active = active == cat;
        row()
            .key(key)
            .role("tab")
            .label(label)
            .checked(is_active)
            .cursor(Cursor::Pointer)
            .size(tab_w, 26.0)
            .center()
            .gap(6.0)
            .radius(6.5)
            .on_press(move |st: &mut TearState| {
                st.debloat_body_gen = st.debloat_body_gen.wrapping_add(1);
                st.debloat_category = cat;
                if !is_active {
                    st.play_sound(SoundCue::TabSwitch);
                }
            })
            .child(
                text(label)
                    .font(theme::font_sans(12.0, 500.0))
                    .color(if is_active {
                        Color::WHITE.alpha(0.94)
                    } else {
                        Color::WHITE.alpha(0.48)
                    }),
            )
            .child(
                text(count.to_string())
                    .font(theme::FONT_MICRO)
                    .color(Color::WHITE.alpha(0.36)),
            )
    };

    let mut tabs = el().key("debloat-tabs")
        .size(tab_w * 3.0 + pad * 2.0, 32.0)
        .shrink_by(0.0)
        .padding(pad)
        .radius(9.0)
        .fill(theme::BG_SUBTLE_TRACK)
        .border(1.0, Color::WHITE.alpha(0.08))
        .attach_glass_tracking("debloat-tabs")
        .child(
            el().key("tab-indicator")
                .size(tab_w, 26.0)
                .absolute(indicator_x, pad)
                .radius(6.5)
                .fill(Color::WHITE.alpha(0.09))
                .border(1.0, Color::WHITE.alpha(0.08))
                .lead(motion::LEAD, motion::DEFAULT),
        )
        .child(
            row()
                .child(tab(
                    "debloat-tab-desktop",
                    "Desktop apps",
                    desktop_count,
                    AppCategory::Desktop,
                ))
                .child(tab(
                    "debloat-tab-store",
                    "Store apps",
                    store_count,
                    AppCategory::Store,
                ))
                .child(tab(
                    "debloat-tab-startup",
                    "Startup",
                    s.live.startup.len(),
                    AppCategory::Startup,
                )),
        );
    if let Some(rim) = glass_rim_overlay(s, "debloat-tabs", 9.0) {
        tabs = tabs.child(rim);
    }
    tabs
}

fn action_buttons(s: &TearState, selected_count: usize) -> El {
    let auto_loading = s.debloat_auto_phase == MorphPhase::Loading;
    let (auto_label, auto_icon, auto_disabled) = match s.debloat_auto_phase {
        MorphPhase::Idle => (
            "Auto Debloat".to_string(),
            Some(icons::wand(Color::WHITE.alpha(0.78))),
            false,
        ),
        MorphPhase::Loading => ("Scanning…".to_string(), None, true),
        MorphPhase::Success => (
            s.debloat_auto_success_label.clone(),
            Some(icons::check(theme::ACCENT_GPU)),
            false,
        ),
    };

    let rm_loading = s.debloat_uninstall_phase == MorphPhase::Loading;
    let (rm_label, rm_count, rm_icon, rm_disabled, rm_ambient) = match s.debloat_uninstall_phase {
        MorphPhase::Loading => (
            "Removing…".to_string(),
            None,
            None,
            true,
            Some(AmbientTone::Red),
        ),
        MorphPhase::Success => (
            "Removed".to_string(),
            None,
            Some(icons::check(theme::ACCENT_GPU)),
            true,
            None,
        ),
        MorphPhase::Idle => {
            if selected_count > 0 {
                (
                    "Uninstall".to_string(),
                    Some(selected_count.to_string()),
                    Some(icons::trash(Color::WHITE.alpha(0.86))),
                    false,
                    Some(AmbientTone::Red),
                )
            } else {
                (
                    "Uninstall".to_string(),
                    None,
                    Some(icons::trash(Color::WHITE.alpha(0.34))),
                    true,
                    None,
                )
            }
        }
    };

    row()
        .key("debloat-actions")
        .gap(8.0)
        .center_y()
        .child(morph_button_noblur(
            "debloat-auto-button",
            auto_label,
            auto_icon,
            auto_loading,
            32.0,
            auto_disabled,
            None,
            s.debloat_auto_phase,
            |st, _| st.trigger_auto_debloat(),
            glass_hover_rim(s, "debloat-auto-button"),
                            s.button_morphs.get("debloat-auto-button"),
        ))
        .child(morph_button_styled(
            "debloat-uninstall-button",
            rm_label,
            rm_count,
            rm_icon,
            rm_loading,
            32.0,
            rm_disabled,
            ButtonSurface::FrostedNoBlur,
            rm_ambient,
            s.debloat_uninstall_phase,
            |st, _| st.trigger_uninstall_selected(),
            glass_hover_rim(s, "debloat-uninstall-button"),
                            s.button_morphs.get("debloat-uninstall-button"),
        ))
}
