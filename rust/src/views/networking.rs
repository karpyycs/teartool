//! Networking view: Bufferbloat Grade with WGSL maze-dither spectrum chamber,
//! dual-lane Internet Speed monitor, ordered pixel-dither Latency bars,
//! Your Connection activity matrix, Latency Distribution swarm/details card,
//! and bottom action bar with upward-expanding frosted DNS resolver menu.

use rune::{
    BackdropBlur, Color, Cursor, El, LineCap, PointerEvent, ScrollSpec, Shape, Transition, Tx,
    canvas, col, el, row, text,
};

use crate::data::network_test::{
    ActivityRating, BufferbloatGrade, DNS_PRESETS, DnsPresetId, LatencyStats, TestPhase,
    compute_latency_stats, dns_preset, evaluate_connection_activities,
};
use crate::icons;
use crate::shaders::{
    AmbientTone, bufferbloat_spectrum_shader, latency_dither_bar_shader, srgb_u8_f32,
};
use crate::state::{Menu, TearState};
use crate::theme;
use crate::ui::{
    ButtonSurface, GlassTrackingExt, MorphPhase, glass_hover_rim, glass_rim_overlay, morph_button_styled,
    tear_card,
};

const SPEED_W: f32 = 200.0;
const SPEED_H: f32 = 44.0;
const DIST_W: f32 = 280.0;
const DIST_H: f32 = 28.0;

pub fn networking_view(s: &TearState) -> El {
    let snap = &s.net_snapshot;
    let is_running = s.is_net_running();

    let unloaded_stats = compute_latency_stats(&snap.unloaded_samples);
    let download_stats = compute_latency_stats(&snap.download_samples);
    let upload_stats = compute_latency_stats(&snap.upload_samples);
    let activities = evaluate_connection_activities(snap);

    let peak_ms = 60.0_f32
        .max(unloaded_stats.map_or(0.0, |st| st.max))
        .max(download_stats.map_or(0.0, |st| st.max))
        .max(upload_stats.map_or(0.0, |st| st.max));
    let scale_max_ms = (peak_ms / 20.0).ceil() * 20.0;

    let top_row = el()
        .key("network-top-row")
        .w_full()
        .equal_columns(3)
        .gap(11.0)
        .child(grade_card(s, snap.grade, s.net_displayed_share, is_running))
        .child(speed_card(
            s,
            snap.download_mbps,
            snap.upload_mbps,
            &snap.download_trace,
            &snap.upload_trace,
        ))
        .child(latency_bars_card(
            s,
            snap.unloaded_ms,
            snap.download_active_delta_ms,
            snap.upload_active_delta_ms,
            snap.phase,
            s.net_displayed_bar_pcts,
        ));

    let middle_row = el()
        .key("network-middle-row")
        .w_full()
        .equal_columns(2)
        .gap(11.0)
        .grow(1.0)
        .min_h(258.0)
        .child(connection_card(s, &activities, is_running))
        .child(distribution_card(
            s,
            s.net_show_details,
            snap.phase,
            &snap.unloaded_samples,
            &snap.download_samples,
            &snap.upload_samples,
            unloaded_stats,
            download_stats,
            upload_stats,
            scale_max_ms,
        ));

    col()
        .key("networking-view")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .px(18.0)
        .pt(2.0)
        .pb(18.0)
        .gap(11.0)
        .child(top_row)
        .child(middle_row)
        .child(controls_bar(s))
}

/// Upward-expanding frosted DNS menu overlay pinned at the bottom-right of the main pane.
fn net_dns_trigger(s: &TearState, t: f32) -> El {
    let active_dns = dns_preset(s.net_dns);
    let mut dns_left = row()
        .gap(6.5)
        .center_y()
        .shrink()
        .min_w(0.0)
        .child(icons::icon_el(
            icons::globe(Color::WHITE.alpha(0.58), 1.05),
            12.0,
        ))
        .child(
            text(if s.live.custom_dns {
                "Custom DNS"
            } else if active_dns.id == DnsPresetId::Auto {
                "Auto DNS"
            } else {
                active_dns.provider
            })
            .font(theme::font_sans(12.0, 500.0))
            .color(Color::WHITE.alpha(0.88))
            .group_color(Color::WHITE)
            .truncate(),
        );

    if active_dns.id != DnsPresetId::Auto {
        dns_left = dns_left.child(
            text(active_dns.primary)
                .font(theme::FONT_MICRO)
                .color(Color::WHITE.alpha(0.42))
                .shrink_by(0.0),
        );
    }

    row()
        .key("network-dns-trigger")
        .role("button")
        .label("Select DNS resolver")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .w_full()
        .h(29.0)
        .shrink_by(0.0)
        .px(10.0)
        .justify_between()
        .center_y()
        .gap(7.0)
        .hover_group()
        .fill(Color::TRANSPARENT)
        .linear_gradient(
            std::f32::consts::PI,
            [
                (0.0, Color::WHITE.alpha(0.05)),
                (1.0, Color::WHITE.alpha(0.015)),
            ],
        )
        .on_press(|st: &mut TearState| {
            st.toggle_menu(Menu::NetDns);
        })
        .child(dns_left)
        .child(icons::icon_el(
            icons::chevron_up_rotated(Color::WHITE.alpha(0.48), std::f32::consts::PI * t),
            12.0,
        ))
}

pub fn networking_dns_overlay(s: &TearState) -> Option<El> {
    let open = s.net_dns_open;
    let rev_t = s.net_dns_reveal.t;
    if !open && rev_t <= 0.001 {
        return None;
    }
    let [ax, ay, _aw, ah] = s.net_dns_anchor;

    let t_clamped = rev_t.clamp(0.0, 1.0);
    let border_a = 0.11 + (0.15 - 0.11) * t_clamped;
    let border_c = Color::WHITE.alpha(border_a);
    let hover_border_c = if open {
        Color::WHITE.alpha(0.15)
    } else {
        Color::WHITE.alpha(0.18)
    };

    let trigger = net_dns_trigger(s, t_clamped);

    const OPTIONS_H: f32 = 8.0 + 4.0 * 32.0; // 136.0
    const FULL_H: f32 = 1.0 + OPTIONS_H;     // 137.0
    let overshoot_px = (rev_t - 1.0).max(0.0) * 80.0;
    let drawer_h = FULL_H * t_clamped + overshoot_px;
    let mut options = col().key("network-dns-options").py(4.0).h(OPTIONS_H).shrink_by(0.0);
    for preset in DNS_PRESETS {
        let active = s.net_dns == preset.id && !s.live.custom_dns;
        let label = if preset.id == DnsPresetId::Auto {
            "Automatic"
        } else {
            preset.provider
        };
        let ip_label = if preset.id == DnsPresetId::Auto {
            "ISP"
        } else {
            preset.primary
        };
        let pid = preset.id;

        let mut right_meta = row().gap(6.0).center_y().shrink_by(0.0).child(
            text(ip_label)
                .font(theme::FONT_MICRO)
                .color(Color::WHITE.alpha(0.40)),
        );
        if active {
            right_meta = right_meta.child(icons::icon_el(icons::check(Color::WHITE), 11.5));
        }

        let row_el = row()
            .key(format!("dns-{}", label))
            .role("option")
            .label(label)
            .checked(active)
            .cursor(Cursor::Pointer)
            .w_full()
            .h(32.0)
            .px(10.0)
            .justify_between()
            .center_y()
            .gap(8.0)
            .hover_group()
            .fill(if active {
                Color::WHITE.alpha(0.06)
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(Color::WHITE.alpha(0.035))
            .on_press(move |st: &mut TearState| {
                st.select_dns(pid);
                st.close_menu(Menu::NetDns);
            })
            .child(
                text(label)
                    .font(theme::font_sans(12.0, if active { 500.0 } else { 400.0 }))
                    .color(if active {
                        Color::WHITE
                    } else {
                        Color::WHITE.alpha(0.62)
                    })
                    .group_color(Color::WHITE)
                    .truncate(),
            )
            .child(right_meta);
        options = options.child(row_el);
    }

    let divider = crate::ui::inset_divider(10.0, 0.075).key("network-dns-divider");
    let drawer_content = col()
        .key("network-dns-drawer-content")
        .w_full()
        .h(FULL_H)
        .absolute(0.0, drawer_h - FULL_H)
        .child(options)
        .child(divider);

    let drawer = el()
        .key("network-dns-drawer")
        .w_full()
        .h(drawer_h)
        .shrink_by(0.0)
        .clip_rounded(0.0)
        .child(drawer_content);

    let box_h = 31.0 + drawer_h;
    let box_top = (ay + ah) - box_h;
    let mut box_el = col()
        .key("network-dns-box")
        .transition(Transition::none())
        .mount_whole()
        .pin(Some((ax - theme::SIDEBAR_W).round()), Some(box_top), None, None)
        .w(178.0)
        .h(box_h)
        .radius(8.0)
        .clip_rounded(8.0)
        .fill(Color::srgba_u8(16, 16, 16, 184))
        .backdrop_blur(BackdropBlur::new(12.0))
        .border(1.0, border_c)
        .hover_border(hover_border_c)
        .on_hover_change({
            let k = "network-dns-box".to_string();
            move |st: &mut TearState, inside: bool, _tx: &mut Tx| st.set_glass_hover(&k, inside)
        })
        .on_pointer_move_local({
            let k = "network-dns-box".to_string();
            move |st: &mut TearState, p: PointerEvent, _tx: &mut Tx| {
                st.set_glass_pointer_event(&k, p)
            }
        })
        .child(drawer)
        .child(trigger);
    if let Some(shadow) = crate::ui::dropdown_shadow(&s.net_dns_reveal, -18.0, 0.72) {
        box_el = box_el.box_shadow(shadow);
    }
    if !s.net_dns_reveal.active {
        if let Some(rim) = glass_rim_overlay(s, "network-dns-box", 8.0) {
            box_el = box_el.child(rim);
        }
    }

    let mut root = el()
        .key("network-dns-overlay")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .transition(Transition::none());
    if open {
        root = root.child(
            el().key("network-dns-backdrop")
                .transition(Transition::none())
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .on_press(|st: &mut TearState| {
                    st.close_menu(Menu::NetDns);
                }),
        );
    }
    Some(root.child(box_el))
}

fn grade_card(s: &TearState, grade: Option<BufferbloatGrade>, latency_share: f32, is_running: bool) -> El {
    let grade_text = grade.map_or("—", BufferbloatGrade::as_str);
    let grade_color = BufferbloatGrade::accent_color(grade);
    let share = latency_share.clamp(0.18, 0.82);

    let spectrum = el()
        .key("bufferbloat-spectrum")
        .w_full()
        .h(56.0)
        .radius(8.0)
        .fill(Color::srgba_u8(11, 11, 11, 204))
        .border(1.0, Color::WHITE.alpha(0.08))
        .clip_rounded(8.0)
        .child(
            // Left chamber: rose-violet WGSL 6x6 maze-dither Latency field
            el().key("spectrum-left")
                .pin_frac(Some(0.0), Some(0.0), Some(1.0 - share), Some(0.0))
                .linear_gradient(
                    std::f32::consts::FRAC_PI_2,
                    [
                        (0.0, Color::srgba_u8(139, 92, 246, 26)),
                        (0.55, Color::srgba_u8(192, 132, 252, 41)),
                        (1.0, Color::srgba_u8(236, 72, 153, 52)),
                    ],
                )
                .child(
                    el().key("spectrum-dither")
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .shader(bufferbloat_spectrum_shader(is_running)),
                ),
        )
        .child(
            // Right chamber: silky frosted sky-teal Load headroom
            el().key("spectrum-right")
                .pin_frac(Some(share), Some(0.0), Some(0.0), Some(0.0))
                .radial_gradient(
                    [0.38, 0.50],
                    0.95,
                    [
                        (0.0, Color::srgba_u8(94, 194, 166, 87)),
                        (0.48, Color::srgba_u8(56, 189, 248, 51)),
                        (1.0, Color::srgba_u8(14, 165, 233, 15)),
                    ],
                )
                .child(
                    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .linear_gradient(
                            std::f32::consts::PI,
                            [
                                (0.0, Color::WHITE.alpha(0.045)),
                                (0.5, Color::TRANSPARENT),
                                (1.0, Color::BLACK.alpha(0.24)),
                            ],
                        ),
                ),
        )
        .child(
            // Precision frosted balance divider centered exactly on `share`
            col()
                .key("spectrum-divider")
                .pin_frac(Some(share), Some(0.0), None, Some(0.0))
                .w(0.0)
                .h_full()
                .items_center()
                .justify_between()
                .child(
                    el().size(5.0, 5.0)
                        .radius(2.5)
                        .fill(Color::WHITE.alpha(0.55))
                        .border(1.0, Color::BLACK.alpha(0.60)),
                )
                .child(
                    el().w(1.5)
                        .grow(1.0)
                        .fill(Color::WHITE.alpha(0.36))
                        .shadow(0.0, 8.0, Color::WHITE.alpha(0.26)),
                )
                .child(
                    el().size(5.0, 5.0)
                        .radius(2.5)
                        .fill(Color::WHITE.alpha(0.55))
                        .border(1.0, Color::BLACK.alpha(0.60)),
                ),
        );

    let legend = row()
        .key("grade-legend")
        .gap(14.0)
        .center_y()
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(
                    el().size(3.0, 10.0)
                        .radius(1.5)
                        .fill(theme::ACCENT_MAGENTA.alpha(0.82)),
                )
                .child(
                    text("Latency")
                        .font(theme::font_sans(12.0, 400.0))
                        .color(Color::WHITE.alpha(0.52)),
                ),
        )
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(
                    el().size(3.0, 10.0)
                        .radius(1.5)
                        .fill(theme::ACCENT_GPU.alpha(0.82)),
                )
                .child(
                    text("Load")
                        .font(theme::font_sans(12.0, 400.0))
                        .color(Color::WHITE.alpha(0.52)),
                ),
        );

    tear_card(s, "network-grade-card")
        .min_h(192.0)
        .padding(14.0)
        .justify_between()
        .child(
            row()
                .w_full()
                .items_start()
                .justify_between()
                .gap(8.0)
                .child(
                    text("Bufferbloat Grade")
                        .font(theme::FONT_CARD_HEADER)
                        .color(Color::WHITE.alpha(0.88)),
                )
                .child(
                    text(grade_text)
                        .key("network-grade-value")
                        .font(theme::FONT_GRADE)
                        .color(grade_color)
                        .span_baseline_offset(0..grade_text.len(), if grade.is_none() { 1.75 } else { 0.0 }),
                ),
        )
        .child(el().w_full().py(10.0).child(spectrum))
        .child(legend)
}

fn speed_card(
    s: &TearState,
    down_mbps: f32,
    up_mbps: f32,
    down_trace: &[f32],
    up_trace: &[f32],
) -> El {
    let down_max = down_trace
        .iter()
        .copied()
        .fold(950.0_f32, f32::max);
    let up_max = up_trace.iter().copied().fold(520.0_f32, f32::max);

    let fmt_speed = |v: f32| -> String {
        if v <= 0.0 {
            "0".to_string()
        } else if v >= 100.0 {
            format!("{:.0}", v)
        } else {
            format!("{:.1}", v)
        }
    };

    let lane = |key: &'static str,
                label: &'static str,
                val_str: String,
                trace: &[f32],
                max_v: f32,
                color: Color,
                icon: Shape| {
        let shape = build_speed_shape(trace, 28, max_v, color);
        col()
            .key(key)
            .w_full()
            .gap(5.0)
            .child(
                row()
                    .w_full()
                    .items_baseline()
                    .justify_between()
                    .gap(6.0)
                    .child(
                        row()
                            .gap(5.0)
                            .center_y()
                            .child(icons::icon_el(icon, 12.0))
                            .child(
                                text(label)
                                    .font(theme::font_sans(12.0, 500.0))
                                    .color(Color::WHITE.alpha(0.58)),
                            ),
                    )
                    .child(
                        row()
                            .gap(3.0)
                            .items_baseline()
                            .child(
                                text(val_str)
                                    .font(theme::FONT_METRIC_SM)
                                    .color(theme::TEXT_PRIMARY),
                            )
                            .child(
                                text("Mbps")
                                    .font(theme::font_sans(12.0, 500.0))
                                    .color(Color::WHITE.alpha(0.44)),
                            ),
                    ),
            )
            .child(
                el().w_full()
                    .h(40.0)
                    .radius(6.0)
                    .fill(Color::WHITE.alpha(0.018))
                    .border(1.0, Color::WHITE.alpha(0.05))
                    .clip_rounded(6.0)
                    .child(canvas(shape).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))),
            )
    };

    tear_card(s, "network-speed-card")
        .min_h(192.0)
        .padding(14.0)
        .justify_between()
        .child(
            text("Internet Speed")
                .font(theme::FONT_CARD_HEADER)
                .color(Color::WHITE.alpha(0.88)),
        )
        .child(
            col()
                .w_full()
                .gap(10.0)
                .pt(8.0)
                .child(lane(
                    "speed-down",
                    "Download",
                    fmt_speed(down_mbps),
                    down_trace,
                    down_max,
                    theme::ACCENT_CPU,
                    icons::arrow_down(theme::ACCENT_CPU),
                ))
                .child(lane(
                    "speed-up",
                    "Upload",
                    fmt_speed(up_mbps),
                    up_trace,
                    up_max,
                    theme::ACCENT_RAM,
                    icons::arrow_up(theme::ACCENT_RAM),
                )),
        )
}

fn build_speed_shape(values: &[f32], max_slots: usize, max_val: f32, color: Color) -> Shape {
    let mut shape = Shape::new().view_box(SPEED_W, SPEED_H);

    // Subtle midpoint reference hairline
    shape = shape.line(
        [0.0, SPEED_H * 0.5],
        [SPEED_W, SPEED_H * 0.5],
        1.0,
        LineCap::Butt,
        Color::WHITE.alpha(0.045),
    );

    let top_y = 6.0;
    let bottom_y = SPEED_H - 3.0;

    if values.is_empty() {
        return shape.line(
            [0.0, bottom_y],
            [SPEED_W, bottom_y],
            1.0,
            LineCap::Butt,
            color.alpha(0.22),
        );
    }

    let span_y = (bottom_y - top_y).max(1.0);
    let step_x = if max_slots > 1 {
        SPEED_W / (max_slots - 1) as f32
    } else {
        SPEED_W
    };

    let mut raw_pts: Vec<[f32; 2]> = Vec::with_capacity(values.len());
    for (i, &v) in values.iter().enumerate() {
        let norm = (v / max_val.max(1.0)).clamp(0.0, 1.0);
        raw_pts.push([i as f32 * step_x, bottom_y - norm * span_y]);
    }
    if raw_pts.len() == 1 {
        let p = raw_pts[0];
        raw_pts.push([p[0].max(4.0), p[1]]);
    }

    // Smooth cubic-midpoint interpolation matching React `C midX prev.y, midX curr.y, curr.x curr.y`
    let mut pts: Vec<[f32; 2]> = Vec::with_capacity((raw_pts.len() - 1) * 5 + 1);
    pts.push(raw_pts[0]);
    for pair in raw_pts.windows(2) {
        let [x0, y0] = pair[0];
        let [x1, y1] = pair[1];
        for step in 1..=5 {
            let t = step as f32 / 5.0;
            let s = t * t * (3.0 - 2.0 * t);
            pts.push([x0 + (x1 - x0) * t, y0 + (y1 - y0) * s]);
        }
    }

    let mut area = pts.clone();
    if let (Some(&first), Some(&last)) = (pts.first(), pts.last()) {
        area.push([last[0], bottom_y]);
        area.push([first[0], bottom_y]);
    }

    let last_pt = pts.last().copied();
    shape = shape.fill(area, color.alpha(0.16));
    shape = shape.stroke(pts, 1.65, color);

    if let Some([lx, ly]) = last_pt {
        shape = shape.rounded_rect([lx - 4.2, ly - 4.2, 8.4, 8.4], 4.2, color.alpha(0.32));
        shape = shape.rounded_rect([lx - 2.3, ly - 2.3, 4.6, 4.6], 2.3, Color::WHITE);
    }

    shape
}

fn latency_bars_card(
    s: &TearState,
    unloaded_ms: f32,
    down_delta_ms: f32,
    up_delta_ms: f32,
    phase: TestPhase,
    displayed_pcts: [f32; 3],
) -> El {

    struct BarSpec {
        id: &'static str,
        label: &'static str,
        prefix: &'static str,
        ms: f32,
        rgb: [f32; 3],
        tint_top: Color,
        tint_bottom: Color,
        cap_color: Color,
        phase_offset: f32,
        active: bool,
    }

    let cols = [
        BarSpec {
            id: "unloaded",
            label: "Unloaded",
            prefix: "",
            ms: unloaded_ms,
            rgb: srgb_u8_f32(245, 184, 103),
            tint_top: Color::srgba_u8(245, 184, 103, 62),
            tint_bottom: Color::srgba_u8(245, 184, 103, 10),
            cap_color: Color::srgba_u8(252, 211, 148, 217),
            phase_offset: 0.2,
            active: phase == TestPhase::Unloaded,
        },
        BarSpec {
            id: "download",
            label: "Download",
            prefix: "+",
            ms: down_delta_ms,
            rgb: srgb_u8_f32(94, 194, 166),
            tint_top: Color::srgba_u8(94, 194, 166, 62),
            tint_bottom: Color::srgba_u8(94, 194, 166, 10),
            cap_color: Color::srgba_u8(138, 228, 202, 217),
            phase_offset: 1.9,
            active: phase == TestPhase::Download,
        },
        BarSpec {
            id: "upload",
            label: "Upload",
            prefix: "+",
            ms: up_delta_ms,
            rgb: srgb_u8_f32(157, 140, 240),
            tint_top: Color::srgba_u8(157, 140, 240, 66),
            tint_bottom: Color::srgba_u8(157, 140, 240, 13),
            cap_color: Color::srgba_u8(196, 184, 255, 220),
            phase_offset: 3.7,
            active: phase == TestPhase::Upload,
        },
    ];

    let mut grid = el()
        .key("latency-bars-grid")
        .w_full()
        .equal_columns(3)
        .gap(8.0);

    for (idx, bar) in cols.iter().enumerate() {
        let has_val = bar.ms > 0.0;
        let pct = displayed_pcts[idx];

        let mut fill_el = el()
            .key("bar-fill")
            .w_full()
            .h_frac(pct)
            .radius(5.0)
            .clip_rounded(5.0);

        if has_val {
            fill_el = fill_el
                .linear_gradient(
                    std::f32::consts::PI,
                    [(0.0, bar.tint_top), (1.0, bar.tint_bottom)],
                )
                .child(
                    el().key("dither")
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .shader(latency_dither_bar_shader(
                            bar.rgb,
                            bar.phase_offset,
                            bar.active,
                        )),
                )
                .child(
                    el().key("cap")
                        .pin(Some(0.0), Some(0.0), Some(0.0), None)
                        .h(1.5)
                        .fill(bar.cap_color),
                );
        } else {
            fill_el = fill_el.fill(Color::WHITE.alpha(0.06));
        }

        let well = col()
            .key("well")
            .w(38.0)
            .h(78.0)
            .padding(2.0)
            .justify_end()
            .radius(7.0)
            .fill(Color::WHITE.alpha(0.03))
            .border(1.0, Color::WHITE.alpha(0.055))
            .clip_rounded(7.0)
            .child(fill_el);

        let readout = col()
            .items_center()
            .gap(4.0)
            .child(
                row()
                    .gap(2.0)
                    .items_baseline()
                    .child(
                        text(format!("{}{}", bar.prefix, bar.ms.round() as i32))
                            .font(theme::FONT_METRIC_SM)
                            .color(theme::TEXT_PRIMARY),
                    )
                    .child(
                        text("ms")
                            .font(theme::FONT_CAPTION)
                            .color(Color::WHITE.alpha(0.44)),
                    ),
            )
            .child(
                text(bar.label)
                    .font(theme::FONT_CAPTION)
                    .color(if bar.active {
                        Color::WHITE.alpha(0.88)
                    } else {
                        Color::WHITE.alpha(0.46)
                    }),
            );

        grid = grid.child(
            col()
                .key(format!("lat-{}", bar.id))
                .items_center()
                .gap(9.0)
                .child(well)
                .child(readout),
        );
    }

    tear_card(s, "network-latency-card")
        .min_h(192.0)
        .padding(14.0)
        .justify_between()
        .child(
            text("Latency")
                .font(theme::FONT_CARD_HEADER)
                .color(Color::WHITE.alpha(0.88)),
        )
        .child(el().w_full().pt(10.0).child(grid))
}

fn connection_card(
    s: &TearState,
    activities: &[crate::data::network_test::ConnectionActivity; 5],
    is_running: bool,
) -> El {
    let header = row()
        .key("conn-header")
        .w_full()
        .h(44.0)
        .px(14.0)
        .center_y()
        .child(
            text("Your Connection")
                .font(theme::FONT_CARD_HEADER)
                .color(Color::WHITE.alpha(0.88)),
        );

    let col_head = row()
        .key("conn-cols")
        .w_full()
        .px(14.0)
        .pt(9.0)
        .pb(7.0)
        .center_y()
        .child(
            text("Activity")
                .grow(1.0)
                .font(theme::FONT_CAPTION)
                .color(Color::WHITE.alpha(0.42)),
        )
        .child(
            el().w(52.0).center().child(
                text("Ideal")
                    .font(theme::FONT_CAPTION)
                    .color(Color::WHITE.alpha(0.42)),
            ),
        )
        .child(
            row().w(84.0).justify_end().child(
                text("Currently")
                    .font(theme::FONT_CAPTION)
                    .color(Color::WHITE.alpha(0.42)),
            ),
        );

    let mut rows = col().key("conn-rows").w_full().grow(1.0);
    for (idx, item) in activities.iter().enumerate() {
        let is_last = idx + 1 == activities.len();
        let status_el = match item.rating {
            ActivityRating::Pending => row().w(84.0).justify_end().child(
                text(if is_running { "…" } else { "—" })
                    .font(theme::FONT_CONTROL)
                    .color(Color::WHITE.alpha(0.30)),
            ),
            ActivityRating::Pass => row()
                .w(84.0)
                .justify_end()
                .center_y()
                .gap(5.0)
                .child(icons::icon_el(icons::check(theme::ACCENT_GPU), 13.0))
                .child(
                    text(item.status_text)
                        .font(theme::font_sans(12.0, 500.0))
                        .color(theme::ACCENT_GPU),
                ),
            ActivityRating::Warn => row()
                .w(84.0)
                .justify_end()
                .center_y()
                .gap(5.0)
                .child(icons::icon_el(
                    icons::alert_triangle(theme::ACCENT_AMBER),
                    12.5,
                ))
                .child(
                    text(item.status_text)
                        .font(theme::font_sans(12.0, 500.0))
                        .color(theme::ACCENT_AMBER),
                ),
            ActivityRating::Fail => row()
                .w(84.0)
                .justify_end()
                .center_y()
                .gap(5.0)
                .child(icons::icon_el(icons::x_mark(theme::ACCENT_RED_SOFT), 13.0))
                .child(
                    text(item.status_text)
                        .font(theme::font_sans(12.0, 500.0))
                        .color(theme::ACCENT_RED_SOFT),
                ),
        };

        rows = rows.child(
            row()
                .key(format!("conn-{}", item.id))
                .w_full()
                .grow(1.0)
                .min_h(38.0)
                .px(14.0)
                .center_y()
                .child(
                    text(item.label)
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .pr(6.0)
                        .font(theme::FONT_CONTROL)
                        .color(Color::WHITE.alpha(0.86))
                        .truncate(),
                )
                .child(
                    el().w(52.0).center().child(icons::icon_el(
                        icons::check(Color::WHITE.alpha(0.48)),
                        13.5,
                    )),
                )
                .child(status_el),
        );
        if !is_last {
            rows = rows.child(crate::ui::inset_divider(14.0, 0.05));
        }
    }

    tear_card(s, "network-connection-card")
        .child(header)
        .child(crate::ui::inset_divider(14.0, 0.065))
        .child(col_head)
        .child(crate::ui::inset_divider(14.0, 0.05))
        .child(rows)
}

#[allow(clippy::too_many_arguments)]
fn distribution_card(
    s: &TearState,
    show_details: bool,
    phase: TestPhase,
    unloaded_samples: &[f32],
    download_samples: &[f32],
    upload_samples: &[f32],
    unloaded_stats: Option<LatencyStats>,
    download_stats: Option<LatencyStats>,
    upload_stats: Option<LatencyStats>,
    scale_max_ms: f32,
) -> El {
    let header = row()
        .key("dist-header")
        .w_full()
        .h(44.0)
        .px(14.0)
        .center_y()
        .justify_between()
        .child(
            text("Latency Distribution")
                .font(theme::FONT_CARD_HEADER)
                .color(Color::WHITE.alpha(0.88)),
        )
        .child(
            el().key("network-dist-details-btn")
                .role("button")
                .label(if show_details { "Plot" } else { "Details" })
                .focusable(true)
                .cursor(Cursor::Pointer)
                .px(4.0)
                .py(2.0)
                .on_press(|st: &mut TearState| {
                    st.net_show_details = !st.net_show_details;
                })
                .child(
                    text(if show_details { "Plot" } else { "Details" })
                        .font(theme::font_sans(12.0, 500.0))
                        .color(Color::WHITE.alpha(0.48)),
                ),
        );

    let body = if show_details {
        let col_head = row()
            .w_full()
            .px(14.0)
            .pt(9.0)
            .pb(7.0)
            .center_y()
            .child(
                text("Phase")
                    .grow(1.2)
                    .font(theme::FONT_CAPTION)
                    .color(Color::WHITE.alpha(0.42)),
            )
            .child(
                row().grow(1.0).justify_end().child(
                    text("Min")
                        .font(theme::FONT_CAPTION)
                        .color(Color::WHITE.alpha(0.42)),
                ),
            )
            .child(
                row().grow(1.0).justify_end().child(
                    text("Median")
                        .font(theme::FONT_CAPTION)
                        .color(Color::WHITE.alpha(0.42)),
                ),
            )
            .child(
                row().grow(1.0).justify_end().child(
                    text("Max")
                        .font(theme::FONT_CAPTION)
                        .color(Color::WHITE.alpha(0.42)),
                ),
            );

        let rows_data = [
            ("Unloaded", theme::ACCENT_AMBER, unloaded_stats),
            ("Download", theme::ACCENT_GPU, download_stats),
            ("Upload", theme::ACCENT_RAM, upload_stats),
        ];

        let mut list = col().w_full().grow(1.0);
        for (idx, (label, color, stats)) in rows_data.into_iter().enumerate() {
            let is_last = idx == 2;
            let min_s = stats.map_or("—".to_string(), |st| format!("{:.0} ms", st.min));
            let med_s = stats.map_or("—".to_string(), |st| format!("{:.1} ms", st.median));
            let max_s = stats.map_or("—".to_string(), |st| format!("{:.0} ms", st.max));

            list = list.child(
                row()
                    .key(format!("dist-row-{label}"))
                    .w_full()
                    .grow(1.0)
                    .min_h(50.0)
                    .px(14.0)
                    .center_y()
                    .child(
                        row()
                            .grow(1.2)
                            .gap(7.0)
                            .center_y()
                            .child(el().size(3.0, 11.0).radius(1.5).fill(color.alpha(0.85)))
                            .child(
                                text(label)
                                    .font(theme::font_sans(13.0, 500.0))
                                    .color(Color::WHITE.alpha(0.86)),
                            ),
                    )
                    .child(
                        row().grow(1.0).justify_end().child(
                            text(min_s)
                                .font(theme::font_tnum(13.0, 400.0))
                                .color(Color::WHITE.alpha(0.56)),
                        ),
                    )
                    .child(
                        row().grow(1.0).justify_end().child(
                            text(med_s)
                                .font(theme::font_tnum(13.0, 600.0))
                                .color(theme::TEXT_PRIMARY),
                        ),
                    )
                    .child(
                        row().grow(1.0).justify_end().child(
                            text(max_s)
                                .font(theme::font_tnum(13.0, 400.0))
                                .color(Color::WHITE.alpha(0.56)),
                        ),
                    ),
            );
            if !is_last {
                list = list.child(crate::ui::inset_divider(14.0, 0.05));
            }
        }

        col()
            .w_full()
            .grow(1.0)
            .child(col_head)
            .child(crate::ui::inset_divider(14.0, 0.05))
            .child(list)
    } else {
        let mut plot_col = col()
            .w_full()
            .grow(1.0)
            .px(14.0)
            .py(4.0)
            .justify_evenly()
            .child(distribution_lane(
                "dist-unloaded",
                "Unloaded",
                None,
                unloaded_samples,
                unloaded_stats,
                scale_max_ms,
                theme::ACCENT_AMBER,
                phase == TestPhase::Unloaded,
                false,
            ));
        plot_col = plot_col.child(crate::ui::inset_divider(0.0, 0.05));
        plot_col = plot_col.child(distribution_lane(
            "dist-down",
            "Download Active",
            Some(icons::arrow_down(theme::ACCENT_GPU)),
            download_samples,
            download_stats,
            scale_max_ms,
            theme::ACCENT_GPU,
            phase == TestPhase::Download,
            false,
        ));
        plot_col = plot_col.child(crate::ui::inset_divider(0.0, 0.05));
        plot_col = plot_col.child(distribution_lane(
            "dist-up",
            "Upload Active",
            Some(icons::arrow_up(theme::ACCENT_RAM)),
            upload_samples,
            upload_stats,
            scale_max_ms,
            theme::ACCENT_RAM,
            phase == TestPhase::Upload,
            true,
        ));
        plot_col
    };

    tear_card(s, "network-distribution-card")
        .child(header)
        .child(crate::ui::inset_divider(14.0, 0.065))
        .child(body)
}

#[allow(clippy::too_many_arguments)]
fn distribution_lane(
    key: &'static str,
    label: &'static str,
    icon: Option<Shape>,
    samples: &[f32],
    stats: Option<LatencyStats>,
    scale_max_ms: f32,
    color: Color,
    is_active: bool,
    _is_last: bool,
) -> El {
    let mut title_row = row().gap(6.0).center_y();
    if let Some(sh) = icon {
        title_row = title_row.child(icons::icon_el(sh, 12.0));
    }
    title_row = title_row.child(
        text(label)
            .font(theme::FONT_CONTROL)
            .color(Color::WHITE.alpha(0.84)),
    );

    let readout = match stats {
        Some(st) => row()
            .gap(2.5)
            .items_baseline()
            .child(
                text(format!("{:.1}", st.median))
                    .font(theme::font_tnum(17.0, 600.0))
                    .color(theme::TEXT_PRIMARY),
            )
            .child(
                text("ms")
                    .font(theme::FONT_CAPTION)
                    .color(Color::WHITE.alpha(0.44)),
            ),
        None => row().child(
            text(if is_active { "…" } else { "—" })
                .font(theme::font_tnum(15.0, 500.0))
                .color(Color::WHITE.alpha(0.30)),
        ),
    };

    let plot_shape = build_swarm_shape(samples, stats, scale_max_ms, color);

    col()
        .key(key)
        .w_full()
        .grow(1.0)
        .justify_center()
        .py(11.0)
        .gap(7.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(title_row)
                .child(readout),
        )
        .child(canvas(plot_shape).w_full().h(DIST_H))
}

fn hash2(x: f32, y: f32) -> f32 {
    let s = (x * 12.9898 + y * 78.233).sin() * 43_758.547;
    s - s.floor()
}

fn build_swarm_shape(
    samples: &[f32],
    stats: Option<LatencyStats>,
    scale_max_ms: f32,
    color: Color,
) -> Shape {
    let mut shape = Shape::new().view_box(DIST_W, DIST_H);
    let mid_y = DIST_H * 0.5;
    let x_for = |ms: f32| -> f32 {
        ((ms / scale_max_ms.max(1.0)) * (DIST_W - 8.0) + 4.0).clamp(4.0, DIST_W - 4.0)
    };

    shape = shape.line(
        [0.0, mid_y],
        [DIST_W, mid_y],
        1.0,
        LineCap::Butt,
        Color::WHITE.alpha(0.065),
    );

    if let Some(st) = stats {
        shape = shape.line(
            [x_for(st.min), mid_y],
            [x_for(st.max), mid_y],
            1.4,
            LineCap::Round,
            color.alpha(0.38),
        );
        let x1 = x_for(st.p25);
        let x2 = x_for(st.p75);
        shape = shape.rounded_rect(
            [x1, 6.0, (x2 - x1).max(4.0), DIST_H - 12.0],
            3.5,
            color.alpha(0.22),
        );
    }

    for (idx, &ms) in samples.iter().enumerate() {
        let cx = x_for(ms);
        let jitter = (hash2(idx as f32 + 3.1, ms * 0.7) - 0.5) * 13.0;
        let cy = mid_y + jitter;
        shape = shape.rounded_rect([cx - 2.15, cy - 2.15, 4.3, 4.3], 2.15, color.alpha(0.78));
    }

    if let Some(st) = stats {
        let mx = x_for(st.median);
        shape = shape.line(
            [mx, 3.5],
            [mx, DIST_H - 3.5],
            1.75,
            LineCap::Round,
            Color::WHITE,
        );
    }

    shape
}

fn controls_bar(s: &TearState) -> El {
    let is_running = s.is_net_running();
    let run_label = if is_running {
        format!("Stop · {}%", (s.net_snapshot.progress * 100.0).round() as i32)
    } else if s.net_snapshot.phase == TestPhase::Complete {
        "Run again".to_string()
    } else {
        "Run test".to_string()
    };
    let run_icon = if is_running {
        icons::stop_filled(Color::WHITE.alpha(0.92))
    } else {
        icons::play_filled(Color::WHITE.alpha(0.92))
    };

    let (opt_label, opt_icon, opt_disabled) = match s.net_optimize_phase {
        MorphPhase::Idle => (
            "Optimize Network",
            Some(icons::zap(Color::WHITE.alpha(0.82))),
            false,
        ),
        MorphPhase::Loading => ("Optimizing…", None, true),
        MorphPhase::Success => ("Optimized", Some(icons::check(theme::ACCENT_GPU)), true),
    };

    let (reset_label, reset_icon, reset_disabled) = match s.net_reset_phase {
        MorphPhase::Idle => (
            "Reset",
            Some(icons::rotate_ccw(Color::WHITE.alpha(0.66))),
            false,
        ),
        MorphPhase::Loading => ("Resetting…", None, true),
        MorphPhase::Success => ("Reset", Some(icons::check(theme::ACCENT_GPU)), false),
    };

    // Three blurred buttons under a moving dropdown force cold blur rebuilds every frame.
    let surface = if s.any_popup_open() {
        ButtonSurface::FrostedGlassFlat
    } else {
        ButtonSurface::FrostedGlass
    };

    let opt_loading = s.net_optimize_phase == MorphPhase::Loading;
    let reset_loading = s.net_reset_phase == MorphPhase::Loading;

    let dns_animating = s.net_dns_open || s.net_dns_reveal.t > 0.001;
    let mut dns_trigger = if dns_animating {
        el()
            .key("network-dns-wrap")
            .w(178.0)
            .h(31.0)
            .shrink_by(0.0)
            .no_window_drag()
            .on_layout(|st: &mut TearState, rect| {
                st.net_dns_anchor = rect;
            })
    } else {
        el()
            .key("network-dns-wrap")
            .w(178.0)
            .h(31.0)
            .shrink_by(0.0)
            .no_window_drag()
            .on_layout(|st: &mut TearState, rect| {
                st.net_dns_anchor = rect;
            })
            .child(
                col()
                    .key("network-dns-closed")
                    .transition(Transition::none())
                    .mount_whole()
                    .w_full()
                    .h_full()
                    .radius(8.0)
                    .clip_rounded(8.0)
                    .fill(Color::srgba_u8(16, 16, 16, 184))
                    .backdrop_blur(BackdropBlur::new(12.0))
                    .border(1.0, Color::WHITE.alpha(0.11))
                    .hover_border(Color::WHITE.alpha(0.18))
                    .justify_end()
                    .child(net_dns_trigger(s, 0.0))
                    .attach_glass_tracking("network-dns-closed"),
            )
    };
    if let Some(rim) = glass_rim_overlay(s, "network-dns-closed", 8.0) {
        dns_trigger = dns_trigger.child(rim);
    }

    tear_card(s, "network-controls")
        .w_full()
        .px(12.0)
        .py(10.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    row()
                        .gap(7.0)
                        .center_y()
                        .child(morph_button_styled(
                            "network-run-test-btn",
                            run_label,
                            None,
                            Some(run_icon),
                            false,
                            31.0,
                            false,
                            surface,
                            if is_running {
                                Some(AmbientTone::Teal)
                            } else {
                                None
                            },
                            MorphPhase::Idle,
                            |st, _| st.toggle_net_test(),
                            glass_hover_rim(s, "network-run-test-btn"),
                            s.button_morphs.get("network-run-test-btn"),
                        ))
                        .child(morph_button_styled(
                            "network-optimize-btn",
                            opt_label,
                            None,
                            opt_icon,
                            opt_loading,
                            31.0,
                            opt_disabled,
                            surface,
                            None,
                            s.net_optimize_phase,
                            |st, _| st.start_net_optimize(),
                            glass_hover_rim(s, "network-optimize-btn"),
                            s.button_morphs.get("network-optimize-btn"),
                        ))
                        .child(morph_button_styled(
                            "network-reset-btn",
                            reset_label,
                            None,
                            reset_icon,
                            reset_loading,
                            31.0,
                            reset_disabled,
                            surface,
                            None,
                            s.net_reset_phase,
                            |st, _| st.start_net_reset(),
                            glass_hover_rim(s, "network-reset-btn"),
                            s.button_morphs.get("network-reset-btn"),
                        )),
                )
                .child(dns_trigger),
        )
}
