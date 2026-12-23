//! Home view: 3 live sparkline cards (CPU, GPU, RAM), dual-lane thermal monitor
//! with smooth cubic curves & warm ambient wash, GPU-dithered OptimizeCard, and
//! interactive segmented DiskCard with 520ms animated used-GB count-down.

use std::f32::consts::PI;

use rune::{
    Color, Cursor, El, LineCap, ScrollSpec, Shape, ShapeGradient, canvas, col, el, row, text,
};

use crate::data::telemetry::{
    HISTORY_LENGTH, TempUnit, ease_in_out_quad, format_temp,
};
use crate::icons;
use crate::shaders::disk_segment_dither_shader;
use crate::shaders::optimize_dither_shader;
use crate::state::{TearState, TempLane};
use crate::theme;
use crate::ui::{MorphPhase, glass_hover_rim, morph_button, tear_card, tear_checkbox};

const SPARK_W: f32 = 220.0;
const SPARK_H: f32 = 142.0;
const SPARK_GRID_COLS: usize = 8;
const SPARK_GRID_ROWS: usize = 5;

const TEMP_W: f32 = 640.0;
const TEMP_H: f32 = 300.0;
const TEMP_GRID_COLS: usize = 12;
const TEMP_GRID_ROWS: usize = 6;

pub fn home_view(s: &TearState) -> El {
    let eased = ease_in_out_quad(s.telemetry_progress);
    let cpu_val = (s.telemetry_prev.cpu_usage
        + (s.telemetry_curr.cpu_usage - s.telemetry_prev.cpu_usage) * eased)
        .round() as i32;
    let gpu_val = match (s.telemetry_prev.gpu_usage, s.telemetry_curr.gpu_usage) {
        (Some(p), Some(c)) => ((p + (c - p) * eased).round() as i32).to_string(),
        _ => "—".to_string(),
    };
    let ram_gb = s.telemetry_prev.ram_used_gb
        + (s.telemetry_curr.ram_used_gb - s.telemetry_prev.ram_used_gb) * eased;

    let top_row = el()
        .key("home-top-cards")
        .w_full()
        .equal_columns(3)
        .gap(11.0)
        .child(sparkline_card(
            s,
            "glass-card-1",
            "CPU",
            format!("{cpu_val}%"),
            &s.telemetry_curr.cpu_history,
            theme::ACCENT_CPU,
            theme::ACCENT_CPU_FILL,
            s.telemetry_tick,
            s.telemetry_progress,
        ))
        .child(sparkline_card(
            s,
            "glass-card-2",
            "GPU",
            format!("{gpu_val}%"),
            &s.telemetry_curr.gpu_history,
            theme::ACCENT_GPU,
            theme::ACCENT_GPU_FILL,
            s.telemetry_tick,
            s.telemetry_progress,
        ))
        .child(sparkline_card(
            s,
            "glass-card-3",
            "RAM",
            format!("{ram_gb:.1} GB"),
            &s.telemetry_curr.ram_history,
            theme::ACCENT_RAM,
            theme::ACCENT_RAM_FILL,
            s.telemetry_tick,
            s.telemetry_progress,
        ));

    let bottom_row = el()
        .key("home-bottom-actions")
        .w_full()
        .equal_columns(2)
        .gap(11.0)
        .child(optimize_card(s))
        .child(disk_card(s));

    col()
        .key("home-view")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .px(18.0)
        .pt(2.0)
        .pb(18.0)
        .gap(12.0)
        .child(top_row)
        .child(temperature_card(s))
        .child(bottom_row)
}

#[allow(clippy::too_many_arguments)]
fn sparkline_card(
    s: &TearState,
    key: &'static str,
    label: &'static str,
    value: String,
    values: &[f32],
    stroke: Color,
    fill_color: Color,
    tick: u64,
    progress: f32,
) -> El {
    let shape = build_sparkline_shape(values, stroke, fill_color, tick, progress);

    tear_card(s, key)
        .h(142.0)
        .child(
            canvas(shape)
                .key("sparkline")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .mask_linear(PI, [(0.0, 0.25), (0.30, 0.88), (1.0, 1.0)]),
        )
        .child(
            row()
                .key("header")
                .px(14.0)
                .pt(13.0)
                .gap(8.0)
                .items_baseline()
                .child(
                    text(value)
                        .key("value")
                        .font(theme::FONT_METRIC_LG)
                        .color(theme::TEXT_PRIMARY),
                )
                .child(
                    text(label)
                        .key("label")
                        .font(theme::font_sans(12.0, 500.0))
                        .color(Color::WHITE.alpha(0.55)),
                ),
        )
}

fn build_sparkline_shape(
    values: &[f32],
    stroke: Color,
    fill_color: Color,
    tick: u64,
    progress: f32,
) -> Shape {
    let mut shape = Shape::new().view_box(SPARK_W, SPARK_H);

    let grid_step = SPARK_W / SPARK_GRID_COLS as f32;
    let step_x = SPARK_W / (HISTORY_LENGTH.saturating_sub(2).max(1) as f32);
    let grid_shift = -(((tick as f32 + progress) * step_x) % grid_step);

    let grid_col = Color::WHITE.alpha(0.085);

    for i in 0..=(SPARK_GRID_COLS + 2) {
        let x = (i as f32 - 1.0) * grid_step + grid_shift;
        shape = shape.line([x, 0.0], [x, SPARK_H], 1.0, LineCap::Butt, grid_col);
    }
    for i in 1..SPARK_GRID_ROWS {
        let y = (i as f32 / SPARK_GRID_ROWS as f32) * SPARK_H;
        shape = shape.line([0.0, y], [SPARK_W, y], 1.0, LineCap::Butt, grid_col);
    }

    if values.len() < 2 {
        return shape;
    }

    let trace_shift = -progress * step_x;
    let top_pad = 36.0;
    let usable_h = (SPARK_H - top_pad - 2.0).max(1.0);

    let mut line_pts: Vec<[f32; 2]> = Vec::with_capacity(values.len());
    for (i, &raw) in values.iter().enumerate() {
        let norm = (raw.clamp(0.0, 100.0)) / 100.0;
        let x = i as f32 * step_x + trace_shift;
        let y = top_pad + usable_h * (1.0 - norm);
        line_pts.push([x, y]);
    }

    let mut area_pts = line_pts.clone();
    if let (Some(&first), Some(&last)) = (line_pts.first(), line_pts.last()) {
        area_pts.push([last[0], SPARK_H]);
        area_pts.push([first[0], SPARK_H]);
    }

    shape = shape.fill(area_pts, fill_color.alpha(0.15));
    shape = shape.stroke(line_pts, 1.35, stroke);
    shape
}

fn temperature_card(s: &TearState) -> El {
    let eased = ease_in_out_quad(s.telemetry_progress);
    let has_cpu = s.telemetry_curr.cpu_temp_c.is_some();
    let has_gpu = s.telemetry_curr.gpu_temp_c.is_some();
    let prev_cpu_c = s.telemetry_prev.cpu_temp_c.unwrap_or(0.0);
    let curr_cpu_c = s.telemetry_curr.cpu_temp_c.unwrap_or(0.0);
    let prev_gpu_c = s.telemetry_prev.gpu_temp_c.unwrap_or(0.0);
    let curr_gpu_c = s.telemetry_curr.gpu_temp_c.unwrap_or(0.0);
    let cpu_c = prev_cpu_c + (curr_cpu_c - prev_cpu_c) * eased;
    let gpu_c = prev_gpu_c + (curr_gpu_c - prev_gpu_c) * eased;
    let unit_toggle = row()
        .key("temp-unit-group")
        .gap(8.0)
        .center_y()
        .on_hover_change(|st: &mut TearState, hovered: bool, _| {
            if hovered {
                st.hovered_temp_lane = None;
            }
        })
        .child(unit_btn("°C", TempUnit::C, s.temp_unit == TempUnit::C))
        .child(unit_btn("°F", TempUnit::F, s.temp_unit == TempUnit::F));
    let grid_shape = build_temp_grid_shape(s.telemetry_tick, s.telemetry_progress);
    let mut ambient_final = el().key("temp-ambient-wash")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    let (header_left, lanes, trace_shape) = if has_cpu && has_gpu {
        let trace_shape = build_temp_traces_shape(
            &s.telemetry_curr.cpu_temp_history,
            &s.telemetry_curr.gpu_temp_history,
            s.telemetry_progress,
            false,
            false,
            false,
            false,
        );
        let upper_lane = row()
            .key("temp-lane-cpu")
            .w_full()
            .grow(1.0)
            .px(14.0)
            .pt(13.0)
            .items_start()
            .justify_between()
            .on_hover_change(|st: &mut TearState, hovered: bool, _| {
                if hovered {
                    st.hovered_temp_lane = Some(TempLane::Cpu);
                } else if st.hovered_temp_lane == Some(TempLane::Cpu) {
                    st.hovered_temp_lane = None;
                }
            })
            .child(
                row()
                    .key("cpu-readout")
                    .gap(7.0)
                    .items_baseline()
                    .child(
                        text(format_temp(cpu_c, s.temp_unit))
                            .key("temp-value-cpu")
                            .font(theme::FONT_METRIC_LG)
                            .color(theme::TEXT_PRIMARY),
                    )
                    .child(
                        text("CPU")
                            .key("cpu-label")
                            .font(theme::FONT_CAPTION)
                            .color(Color::WHITE.alpha(0.55)),
                    ),
            )
            .child(unit_toggle.clone());
        let lower_lane = row()
            .key("temp-lane-gpu")
            .w_full()
            .grow(1.0)
            .px(14.0)
            .pt(13.0)
            .items_start()
            .on_hover_change(|st: &mut TearState, hovered: bool, _| {
                if hovered {
                    st.hovered_temp_lane = Some(TempLane::Gpu);
                } else if st.hovered_temp_lane == Some(TempLane::Gpu) {
                    st.hovered_temp_lane = None;
                }
            })
            .child(
                row()
                    .key("gpu-readout")
                    .gap(7.0)
                    .items_baseline()
                    .child(
                        text(format_temp(gpu_c, s.temp_unit))
                            .key("temp-value-gpu")
                            .font(theme::FONT_METRIC_LG)
                            .color(theme::TEXT_PRIMARY),
                    )
                    .child(
                        text("GPU")
                            .key("gpu-label")
                            .font(theme::FONT_CAPTION)
                            .color(Color::WHITE.alpha(0.55)),
                    ),
            );
        ambient_final = ambient_final.clone().linear_gradient(
            PI,
            [
                (0.0, Color::srgba_u8(239, 198, 184, 7)),
                (0.52, Color::srgba_u8(237, 224, 200, 4)),
                (1.0, Color::srgba_u8(235, 218, 182, 7)),
            ],
        );
        let header_left = row()
            .key("temp-header-left")
            .gap(7.0)
            .items_baseline()
            .child(text(format_temp(cpu_c, s.temp_unit)).key("temp-value-cpu").font(theme::FONT_METRIC_LG).color(theme::TEXT_PRIMARY))
            .child(text("CPU").key("cpu-label").font(theme::FONT_CAPTION).color(Color::WHITE.alpha(0.55)));
        let lanes = col()
            .key("temp-lanes")
            .w_full()
            .h_full()
            .child(upper_lane)
            .child(lower_lane);
        (header_left, lanes, trace_shape)
    } else if !has_cpu && has_gpu {
        let trace_shape = single_temp_trace(
            &s.telemetry_curr.gpu_temp_history,
            s.telemetry_progress,
            66.0,
            266.0,
            TEMP_H,
            theme::ACCENT_TEMP_GPU_STROKE,
            theme::ACCENT_TEMP_GPU_FILL,
        );
        ambient_final = ambient_final.clone().linear_gradient(
            PI,
            [
                (0.0, Color::srgba_u8(235, 218, 182, 8)),
                (1.0, Color::TRANSPARENT),
            ],
        );
        let lane = row()
            .key("temp-lane-gpu-full")
            .w_full()
            .grow(1.0)
            .px(14.0)
            .pt(13.0)
            .items_start()
            .justify_between()
            .child(
                row()
                    .key("gpu-readout")
                    .gap(7.0)
                    .items_baseline()
                    .child(
                        text(format_temp(gpu_c, s.temp_unit))
                            .key("temp-value-gpu")
                            .font(theme::FONT_METRIC_LG)
                            .color(theme::TEXT_PRIMARY),
                    )
                    .child(
                        text("GPU")
                            .key("gpu-label")
                            .font(theme::FONT_CAPTION)
                            .color(Color::WHITE.alpha(0.55)),
                    ),
            )
            .child(unit_toggle.clone());
        let header_left = row()
            .key("temp-header-left")
            .gap(7.0)
            .items_baseline()
            .child(text(format_temp(gpu_c, s.temp_unit)).key("temp-value-gpu").font(theme::FONT_METRIC_LG).color(theme::TEXT_PRIMARY))
            .child(text("GPU").key("gpu-label").font(theme::FONT_CAPTION).color(Color::WHITE.alpha(0.55)));
        let lanes = col()
            .key("temp-lanes")
            .w_full()
            .h_full()
            .child(lane);
        (header_left, lanes, trace_shape)
    } else if has_cpu && !has_gpu {
        let trace_shape = single_temp_trace(
            &s.telemetry_curr.cpu_temp_history,
            s.telemetry_progress,
            66.0,
            266.0,
            TEMP_H,
            theme::ACCENT_TEMP_CPU_STROKE,
            theme::ACCENT_TEMP_CPU_FILL,
        );
        ambient_final = ambient_final.clone().linear_gradient(
            PI,
            [
                (0.0, Color::srgba_u8(239, 198, 184, 8)),
                (1.0, Color::TRANSPARENT),
            ],
        );
        let lane = row()
            .key("temp-lane-cpu-full")
            .w_full()
            .grow(1.0)
            .px(14.0)
            .pt(13.0)
            .items_start()
            .justify_between()
            .child(
                row()
                    .key("cpu-readout")
                    .gap(7.0)
                    .items_baseline()
                    .child(
                        text(format_temp(cpu_c, s.temp_unit))
                            .key("temp-value-cpu")
                            .font(theme::FONT_METRIC_LG)
                            .color(theme::TEXT_PRIMARY),
                    )
                    .child(
                        text("CPU")
                            .key("cpu-label")
                            .font(theme::FONT_CAPTION)
                            .color(Color::WHITE.alpha(0.55)),
                    ),
            )
            .child(unit_toggle.clone());
        let header_left = row()
            .key("temp-header-left")
            .gap(7.0)
            .items_baseline()
            .child(text(format_temp(cpu_c, s.temp_unit)).key("temp-value-cpu").font(theme::FONT_METRIC_LG).color(theme::TEXT_PRIMARY))
            .child(text("CPU").key("cpu-label").font(theme::FONT_CAPTION).color(Color::WHITE.alpha(0.55)));
        let lanes = col()
            .key("temp-lanes")
            .w_full()
            .h_full()
            .child(lane);
        (header_left, lanes, trace_shape)
    } else {
        let trace_shape = Shape::new().view_box(TEMP_W, TEMP_H);
        ambient_final = ambient_final.clone().linear_gradient(
            PI,
            [(0.0, Color::TRANSPARENT), (1.0, Color::TRANSPARENT)],
        );
        let header_left = row()
            .key("temp-header-left")
            .gap(7.0)
            .items_baseline()
            .child(
                text("—")
                    .key("temp-value-none")
                    .font(theme::FONT_METRIC_LG)
                    .color(theme::TEXT_PRIMARY),
            )
            .child(
                text("TEMP")
                    .key("temp-label-none")
                    .font(theme::FONT_CAPTION)
                    .color(Color::WHITE.alpha(0.55)),
            );
        let lanes = col()
            .key("temp-lanes")
            .w_full()
            .h_full()
            .child(
                row()
                    .key("temp-none-row")
                    .w_full()
                    .grow(1.0)
                    .center()
                    .child(
                        text("No thermal sensors detected")
                            .key("temp-none-label")
                            .font(theme::font_sans(13.0, 500.0))
                            .color(Color::WHITE.alpha(0.42)),
                    ),
            );
        (header_left, lanes, trace_shape)
    };
    let _ = header_left;
    tear_card(s, "temperature-monitor")
        .w_full()
        .grow(1.0)
        .min_h(210.0)
        .child(ambient_final)
        .child(
            canvas(grid_shape)
                .key("temp-grid")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .mask_linear(PI, [(0.0, 0.16), (0.26, 0.88), (1.0, 1.0)]),
        )
        .child(
            canvas(trace_shape)
                .key("temp-traces")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .mask_linear(PI, [(0.0, 0.32), (0.18, 1.0), (1.0, 1.0)]),
        )
        .child(lanes)
}

fn unit_btn(label: &'static str, unit: TempUnit, active: bool) -> El {
    el().key(format!("unit-{label}"))
        .role("button")
        .label(label)
        .checked(active)
        .cursor(Cursor::Pointer)
        .px(3.0)
        .py(2.0)
        .on_press(move |st: &mut TearState| {
            st.temp_unit = unit;
        })
        .child(
            text(label)
                .font(theme::font_tnum(11.0, 500.0))
                .color(if active {
                    Color::WHITE.alpha(0.90)
                } else {
                    Color::WHITE.alpha(0.34)
                }),
        )
}

fn build_temp_grid_shape(tick: u64, progress: f32) -> Shape {
    let mut shape = Shape::new().view_box(TEMP_W, TEMP_H);
    let grid_step = TEMP_W / TEMP_GRID_COLS as f32;
    let step_x = TEMP_W / (HISTORY_LENGTH.saturating_sub(2).max(1) as f32);
    let grid_shift = -(((tick as f32 + progress) * step_x) % grid_step);

    for i in 0..=(TEMP_GRID_COLS + 2) {
        let x = (i as f32 - 1.0) * grid_step + grid_shift;
        shape = shape.line([x, 0.0], [x, TEMP_H], 1.0, LineCap::Butt, Color::WHITE.alpha(0.075));
    }
    for i in 1..TEMP_GRID_ROWS {
        let y = (i as f32 / TEMP_GRID_ROWS as f32) * TEMP_H;
        shape = shape.line([0.0, y], [TEMP_W, y], 1.0, LineCap::Butt, Color::WHITE.alpha(0.07));
    }
    shape
}

fn compute_range(values: &[f32]) -> (f32, f32) {
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for &v in values {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if !lo.is_finite() || !hi.is_finite() {
        return (40.0, 60.0);
    }
    let mut min_c = (lo - 2.8).floor();
    let mut max_c = (hi + 2.8).ceil();
    let span = max_c - min_c;
    if span < 8.0 {
        let extra = (8.0 - span) * 0.5;
        min_c -= extra;
        max_c += extra;
    }
    (min_c, max_c)
}

/// Smoothly sample a horizontal cubic-midpoint curve through `raw` points,
/// matching the silky SVG `C midX prev.y, midX curr.y, curr.x curr.y` trace.
fn smooth_cubic_points(raw: &[[f32; 2]], subdivisions: usize) -> Vec<[f32; 2]> {
    if raw.len() < 2 {
        return raw.to_vec();
    }
    let mut out = Vec::with_capacity((raw.len() - 1) * subdivisions + 1);
    out.push(raw[0]);
    for pair in raw.windows(2) {
        let [x0, y0] = pair[0];
        let [x1, y1] = pair[1];
        for step in 1..=subdivisions {
            let t = step as f32 / subdivisions as f32;
            let s = t * t * (3.0 - 2.0 * t);
            out.push([x0 + (x1 - x0) * t, y0 + (y1 - y0) * s]);
        }
    }
    out
}

fn single_temp_trace(
    hist: &[f32],
    progress: f32,
    top_y: f32,
    bottom_y: f32,
    area_bottom_y: f32,
    stroke_col: Color,
    fill_col: Color,
) -> Shape {
    let mut shape = Shape::new().view_box(TEMP_W, TEMP_H);
    let step_x = TEMP_W / (HISTORY_LENGTH.saturating_sub(2).max(1) as f32);
    let trace_shift = -progress * step_x;
    if hist.len() < 2 {
        return shape;
    }
    let (min_c, max_c) = compute_range(hist);
    let range = (max_c - min_c).max(1.0);
    let span_y = (bottom_y - top_y).max(1.0);
    let mut raw_pts = Vec::with_capacity(hist.len());
    for (i, &val) in hist.iter().enumerate() {
        let norm = ((val - min_c) / range).clamp(0.0, 1.0);
        let x = i as f32 * step_x + trace_shift;
        let y = bottom_y - norm * span_y;
        raw_pts.push([x, y]);
    }
    let pts = smooth_cubic_points(&raw_pts, 3);
    let mut area = pts.clone();
    if let (Some(&first), Some(&last)) = (pts.first(), pts.last()) {
        area.push([last[0], area_bottom_y]);
        area.push([first[0], area_bottom_y]);
    }
    let fade = ShapeGradient::vertical(
        fill_col.alpha(0.13),
        Color::TRANSPARENT,
    );
    shape = shape.fill_gradient(area, fade);
    shape = shape.stroke(pts, 1.5, stroke_col);
    shape
}

#[allow(clippy::too_many_arguments)]
fn build_temp_traces_shape(
    cpu_hist: &[f32],
    gpu_hist: &[f32],
    progress: f32,
    cpu_dim: bool,
    gpu_dim: bool,
    cpu_focus: bool,
    gpu_focus: bool,
) -> Shape {
    let mut shape = Shape::new().view_box(TEMP_W, TEMP_H);
    let step_x = TEMP_W / (HISTORY_LENGTH.saturating_sub(2).max(1) as f32);
    let trace_shift = -progress * step_x;

    let draw_lane = |mut sh: Shape,
                     hist: &[f32],
                     top_y: f32,
                     bottom_y: f32,
                     area_bottom_y: f32,
                     stroke_col: Color,
                     fill_col: Color,
                     dimmed: bool,
                     focused: bool,
                     fade_area: bool|
     -> Shape {
        if hist.len() < 2 {
            return sh;
        }
        let (min_c, max_c) = compute_range(hist);
        let range = (max_c - min_c).max(1.0);
        let span_y = (bottom_y - top_y).max(1.0);
        let alpha_mul = if dimmed { 0.42 } else { 1.0 };

        let mut raw_pts = Vec::with_capacity(hist.len());
        for (i, &val) in hist.iter().enumerate() {
            let norm = ((val - min_c) / range).clamp(0.0, 1.0);
            let x = i as f32 * step_x + trace_shift;
            let y = bottom_y - norm * span_y;
            raw_pts.push([x, y]);
        }
        let pts = smooth_cubic_points(&raw_pts, 3);

        let mut area = pts.clone();
        if let (Some(&first), Some(&last)) = (pts.first(), pts.last()) {
            area.push([last[0], area_bottom_y]);
            area.push([first[0], area_bottom_y]);
        }
        if fade_area {
            let fade = ShapeGradient::vertical(
                fill_col.alpha(0.095 * alpha_mul),
                Color::TRANSPARENT,
            );
            sh = sh.fill_gradient(area, fade);
        } else {
            sh = sh.fill(area, fill_col.alpha(0.095 * alpha_mul));
        }
        sh = sh.stroke(
            pts,
            if focused { 1.75 } else { 1.35 },
            stroke_col.alpha(alpha_mul),
        );
        sh
    };

    shape = draw_lane(
        shape,
        cpu_hist,
        68.0,
        134.0,
        178.0,
        theme::ACCENT_TEMP_CPU_STROKE,
        theme::ACCENT_TEMP_CPU_FILL,
        cpu_dim,
        cpu_focus,
        true,
    );
    shape = draw_lane(
        shape,
        gpu_hist,
        196.0,
        270.0,
        TEMP_H,
        theme::ACCENT_TEMP_GPU_STROKE,
        theme::ACCENT_TEMP_GPU_FILL,
        gpu_dim,
        gpu_focus,
        false,
    );
    shape
}

fn optimize_card(s: &TearState) -> El {
    let headline = match s.optimize_phase {
        MorphPhase::Idle => "Optimize",
        MorphPhase::Loading => "Optimizing",
        MorphPhase::Success => "Optimized",
    };

    let loading = s.optimize_phase == MorphPhase::Loading;
    let (btn_label, btn_icon, disabled) = match s.optimize_phase {
        MorphPhase::Idle => ("Run", Some(icons::zap(Color::WHITE.alpha(0.88))), false),
        MorphPhase::Loading => ("Running…", None, true),
        MorphPhase::Success => ("Optimized", Some(icons::check(theme::ACCENT_GPU)), true),
    };

    tear_card(s, "optimize-card")
        .h(126.0)
        .px(16.0)
        .py(15.0)
        .child(
            el().key("optimize-dither-bg")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .shader(optimize_dither_shader(
                    s.optimize_charge,
                    s.optimize_sweep_env,
                    s.optimize_sweep_pos,
                )),
        )
        .child(
            col()
                .key("optimize-foreground")
                .w_full()
                .gap(5.0)
                .child(
                    row()
                        .key("optimize-top")
                        .w_full()
                        .center_y()
                        .justify_between()
                        .gap(10.0)
                        .child(
                            text(headline)
                                .key("optimize-status-value")
                                .font(theme::FONT_METRIC_MD)
                                .color(theme::TEXT_PRIMARY),
                        )
                        .child(morph_button(
                            "optimize-btn",
                            btn_label,
                            btn_icon,
                            loading,
                            26.0,
                            disabled,
                            None,
                            s.optimize_phase,
                            |st, _| st.start_optimize(),
                            glass_hover_rim(s, "optimize-btn"),
                            s.button_morphs.get("optimize-btn"),
                        )),
                )
                .child(
                    text("Optimizes your computer with 1 click.")
                        .key("optimize-sub")
                        .font(theme::FONT_BODY)
                        .color(theme::TEXT_DIM)
                        .truncate(),
                ),
        )
}

fn disk_card(s: &TearState) -> El {
    let hovered_seg = s
        .hovered_disk_segment
        .and_then(|id| s.disk_segments.iter().find(|seg| seg.id == id));

    let readout_val = match hovered_seg {
        Some(seg) => format!("{} GB", seg.gb.round() as i32),
        None => format!("{} GB", s.disk_displayed_used_gb.round() as i32),
    };
    let readout_label = match hovered_seg {
        Some(seg) => seg.label,
        None => "STORAGE",
    };

    let loading = s.disk_clean_phase == MorphPhase::Loading;
    let (btn_label, btn_icon, disabled) = match s.disk_clean_phase {
        MorphPhase::Idle => (
            "Clean up",
            Some(icons::brush_cleaning(Color::WHITE.alpha(0.84))),
            false,
        ),
        MorphPhase::Loading => ("Cleaning…", None, true),
        MorphPhase::Success => ("Cleaned", Some(icons::check(theme::ACCENT_GPU)), true),
    };

    let mut bar = row()
        .key("disk-bar")
        .w_full()
        .h(34.0)
        .radius(8.0)
        .fill(Color::srgba_u8(11, 11, 11, 204))
        .border(1.0, Color::WHITE.alpha(0.08))
        .gap(2.0)
        .clip_rounded(8.0);

    for (idx, seg) in s.disk_segments.iter().enumerate() {
        let displayed_gb = s.disk_displayed_gb.get(idx).copied().unwrap_or(seg.gb);
        let frac = displayed_gb / s.disk_total_gb;
        let (seg_rgb, tint_left, tint_right, seg_phase) = match seg.id {
            "system" => (
                crate::shaders::srgb_u8_f32(195, 202, 214),
                Color::WHITE.alpha(0.14),
                Color::WHITE.alpha(0.22),
                0.0,
            ),
            "files" => (
                crate::shaders::srgb_u8_f32(96, 165, 250),
                Color::srgba_u8(59, 130, 246, 56),
                Color::srgba_u8(59, 130, 246, 92),
                1.6,
            ),
            "apps" => (
                crate::shaders::srgb_u8_f32(94, 194, 166),
                Color::srgba_u8(52, 211, 153, 52),
                Color::srgba_u8(52, 211, 153, 88),
                3.2,
            ),
            _ => (
                crate::shaders::srgb_u8_f32(157, 140, 240),
                Color::srgba_u8(139, 92, 246, 58),
                Color::srgba_u8(139, 92, 246, 96),
                4.8,
            ),
        };
        let seg_id = seg.id;
        let seg_is_active = loading || s.hovered_disk_segment == Some(seg_id);
        let radii = if idx == 0 {
            [8.0, 2.0, 2.0, 8.0]
        } else if idx + 1 == s.disk_segments.len() {
            [2.0, 8.0, 8.0, 2.0]
        } else {
            [2.0; 4]
        };
        bar = bar.child(
            el().key(format!("disk-seg-{seg_id}"))
                .w_frac(frac)
                .h_full()
                .corners(radii)
                .clip_rounded(if idx == 0 || idx + 1 == s.disk_segments.len() { 6.0 } else { 2.0 })
                .linear_gradient(std::f32::consts::FRAC_PI_2, [(0.0, tint_left), (1.0, tint_right)])
                .child(
                    el().key("seg-dither")
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .shader(disk_segment_dither_shader(seg_rgb, seg_phase, seg_is_active))
                        .a11y_hidden(),
                )
                .opacity(s.disk_seg_dim.get(idx).copied().unwrap_or(1.0))
                .on_hover_change(move |st: &mut TearState, hovered: bool, _| {
                    if hovered {
                        st.hovered_disk_segment = Some(seg_id);
                    } else if st.hovered_disk_segment == Some(seg_id) {
                        st.hovered_disk_segment = None;
                    }
                }),
        );

    }

    tear_card(s, "disk-card")
        .h(126.0)
        .px(16.0)
        .py(15.0)
        .justify_between()
        .child(
            col()
                .key("disk-header")
                .w_full()
                .gap(5.0)
                .child(
                    row()
                        .key("disk-top")
                        .w_full()
                        .center_y()
                        .justify_between()
                        .gap(10.0)
                        .child(
                            row()
                                .key("disk-readout")
                                .gap(7.0)
                                .items_baseline()
                                .child(
                                    text(readout_val)
                                        .key("disk-used-value")
                                        .font(theme::FONT_METRIC_MD)
                                        .color(theme::TEXT_PRIMARY),
                                )
                                .child(
                                    text(readout_label)
                                        .key("disk-used-label")
                                        .font(theme::FONT_UPPER_LABEL)
                                        .color(theme::TEXT_DIM),
                                ),
                        )
                        .child(morph_button(
                            "disk-cleanup-btn",
                            btn_label,
                            btn_icon,
                            loading,
                            26.0,
                            disabled,
                            None,
                            s.disk_clean_phase,
                            |st, _| st.start_disk_cleanup(),
                            glass_hover_rim(s, "disk-cleanup-btn"),
                            s.button_morphs.get("disk-cleanup-btn"),
                        )),
                )
                .child(
                    row()
                        .key("disk-options")
                        .w_full()
                        .center_y()
                        .justify_between()
                        // The card grows to fit the longer text. Until it has, the text stays inside
                        // its own space and fades out before the checkbox.
                        .child(
                            row()
                                .key("disk-sub-clip")
                                .shrink()
                                .min_w(0.0)
                                .pr(10.0)
                                .clip_fade_x_edges(0.0, 10.0)
                                .child(
                                    text(if s.live.clean_shader_caches {
                                        "Games may stutter while shaders rebuild"
                                    } else {
                                        "Disk Drive Cleanup"
                                    })
                                    .key("disk-sub")
                                    .font(theme::FONT_BODY)
                                    .color(theme::TEXT_DIM)
                                    .shrink()
                                    .min_w(0.0)
                                    .truncate(),
                                ),
                        )
                        .child(
                            row()
                                .key("disk-shader-option")
                                .gap(6.0)
                                .shrink_by(0.0)
                                .center_y()
                                .cursor(Cursor::Pointer)
                                .on_press(|st: &mut TearState| {
                                    st.live.clean_shader_caches = !st.live.clean_shader_caches;
                                })
                                .child(tear_checkbox(
                                    "disk-shader-check",
                                    s.live.clean_shader_caches,
                                    false,
                                    "Also delete shader caches",
                                    |st, _| st.live.clean_shader_caches = !st.live.clean_shader_caches,
                                ))
                                .child(
                                    text("Shader caches").font(theme::FONT_MICRO).color(theme::TEXT_DIM),
                                ),
                        ),
                ),
        )
        .child(bar)
}
