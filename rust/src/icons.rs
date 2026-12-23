//! Crisp vector Lucide-matched `Shape` icons, bespoke Debloat app brand badges,
//! per-option sort icons, and embedded frosted-glass PNG icons decoded once via
//! Rune's built-in PNG rasterizer.

use std::sync::OnceLock;

use rune::{Color, El, FillRule, ImageLimits, LineCap, Pixels, Shape, SurfaceFit, canvas, el};

use crate::data::debloat_apps::DebloatSortOption;
use crate::data::general_tweaks::{GeneralIconKind, GeneralSortOption};
use crate::shaders::icon_glow_shader;

/// Render a vector icon `Shape` at `size x size`.
pub fn icon_el(shape: Shape, size: f32) -> El {
    canvas(shape).size(size, size).shrink_by(0.0)
}

fn stroked(d: &str, w: f32, color: Color) -> Shape {
    Shape::new()
        .view_box(24.0, 24.0)
        .stroke_svg(d, w, LineCap::Round, color)
}

pub fn home(color: Color) -> Shape {
    Shape::new()
        .view_box(24.0, 24.0)
        .stroke_svg(
            "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8",
            1.5,
            LineCap::Round,
            color,
        )
        .stroke_svg(
            "M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
            1.5,
            LineCap::Round,
            color,
        )
}

pub fn sliders(color: Color) -> Shape {
    let w = 1.5;
    Shape::new()
        .view_box(24.0, 24.0)
        .stroke_svg("M10 5H3", w, LineCap::Round, color)
        .stroke_svg("M12 19H3", w, LineCap::Round, color)
        .stroke_svg("M14 3v4", w, LineCap::Round, color)
        .stroke_svg("M16 17v4", w, LineCap::Round, color)
        .stroke_svg("M21 12h-9", w, LineCap::Round, color)
        .stroke_svg("M21 19h-5", w, LineCap::Round, color)
        .stroke_svg("M21 5h-7", w, LineCap::Round, color)
        .stroke_svg("M8 10v4", w, LineCap::Round, color)
        .stroke_svg("M8 12H3", w, LineCap::Round, color)
}

pub fn package_minus(color: Color) -> Shape {
    let w = 1.5;
    Shape::new()
        .view_box(24.0, 24.0)
        .stroke_svg("M12 22V12", w, LineCap::Round, color)
        .stroke_svg("M16 17h6", w, LineCap::Round, color)
        .stroke_svg(
            "M21 13V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.729l7 4a2 2 0 0 0 2 .001l1.675-.955",
            w,
            LineCap::Round,
            color,
        )
        .stroke_svg("M3.29 7 12 12l8.71-5", w, LineCap::Round, color)
        .stroke_svg("m7.5 4.27 8.997 5.148", w, LineCap::Round, color)
}

pub fn globe(color: Color, w: f32) -> Shape {
    Shape::new()
        .view_box(24.0, 24.0)
        .stroke_svg("M12 2a10 10 0 1 0 0 20a10 10 0 1 0 0-20Z", w, LineCap::Round, color)
        .stroke_svg("M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20", w, LineCap::Round, color)
        .stroke_svg("M2 12h20", w, LineCap::Round, color)
}

pub fn server(color: Color) -> Shape {
    let w = 1.5;
    Shape::new()
        .view_box(24.0, 24.0)
        .stroke_svg(
            "M4 2H20A2 2 0 0 1 22 4V8A2 2 0 0 1 20 10H4A2 2 0 0 1 2 8V4A2 2 0 0 1 4 2Z",
            w,
            LineCap::Round,
            color,
        )
        .stroke_svg(
            "M4 14H20A2 2 0 0 1 22 16V20A2 2 0 0 1 20 22H4A2 2 0 0 1 2 20V16A2 2 0 0 1 4 14Z",
            w,
            LineCap::Round,
            color,
        )
        .rounded_rect([5.0, 5.0, 2.0, 2.0], 1.0, color)
        .rounded_rect([5.0, 17.0, 2.0, 2.0], 1.0, color)
}

pub fn search(color: Color) -> Shape {
    stroked("M11 3a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM21 21l-4.35-4.35", 1.37, color)
}

pub fn arrow_up_down(color: Color) -> Shape {
    stroked(
        "M7 4v16M3 8l4-4 4 4M17 20V4M13 16l4 4 4-4",
        1.29,
        color,
    )
}

pub fn filter(color: Color) -> Shape {
    stroked("M3 5h18l-7 8v6l-4-2v-4L3 5Z", 1.15, color)
}

pub fn chevron_right(color: Color) -> Shape {
    stroked("M9 6l6 6-6 6", 1.24, color)
}

pub fn check(color: Color) -> Shape {
    stroked("M4.5 12.5 9.8 17.8 19.5 6.8", 1.25, color)
}

pub fn minus_mark(color: Color) -> Shape {
    stroked("M5.5 12h13", 1.79, color)
}

pub fn x_mark(color: Color) -> Shape {
    stroked("M6 6l12 12M18 6 6 18", 1.25, color)
}

pub fn rotate_cw(color: Color) -> Shape {
    stroked(
        "M21 12a9 9 0 1 1-2.64-6.36L21 8M21 3v5h-5",
        1.24,
        color,
    )
}

pub fn rotate_ccw(color: Color) -> Shape {
    stroked(
        "M3 12a9 9 0 1 0 2.64-6.36L3 8M3 3v5h5",
        1.15,
        color,
    )
}

pub fn zap(color: Color) -> Shape {
    stroked("M13 2 4 14h7l-1 8 10-12h-7l0-8Z", 1.06, color)
}

pub fn brush_cleaning(color: Color) -> Shape {
    stroked(
        "M16 4l4 4-8.5 8.5L7.5 12.5 16 4ZM7.5 12.5 4 19l6.5-3.5M11 20h9",
        1.0,
        color,
    )
}

pub fn lock(color: Color) -> Shape {
    stroked("M7 11V7a5 5 0 0 1 10 0v4M5 11h14a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1v-8a1 1 0 0 1 1-1Z", 1.5, color)
}

pub fn speaker(color: Color, muted: bool) -> Shape {
    let waves = if muted { "M16 9.5l5 5M21 9.5l-5 5" } else { "M15.5 9a4.2 4.2 0 0 1 0 6M18.4 6.2a8.2 8.2 0 0 1 0 11.6" };
    stroked("M4 9.5h3.2L12 5.5v13l-4.8-4H4v-5Z", 1.5, color).stroke_svg(waves, 1.5, LineCap::Round, color)
}

pub fn wand(color: Color) -> Shape {
    stroked(
        "M15 4V2M15 16v-2M8 9h2M20 9h2M17.8 11.8 19 13M17.8 6.2 19 5M3 21l9-9M12.2 6.2 11 5",
        1.08,
        color,
    )
}

pub fn trash(color: Color) -> Shape {
    stroked(
        "M3 6h18M8 6V4a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v2M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6M10 11v6M14 11v6",
        1.08,
        color,
    )
}

pub fn play_filled(color: Color) -> Shape {
    Shape::new()
        .view_box(24.0, 24.0)
        .fill_svg("M6.5 4.5 19.5 12 6.5 19.5Z", color)
}

pub fn stop_filled(color: Color) -> Shape {
    Shape::new()
        .view_box(24.0, 24.0)
        .rounded_rect([5.0, 5.0, 14.0, 14.0], 2.5, color)
}

pub fn arrow_down(color: Color) -> Shape {
    stroked("M12 5v14M6 13l6 6 6-6", 1.15, color)
}

pub fn arrow_up(color: Color) -> Shape {
    stroked("M12 19V5M6 11l6-6 6 6", 1.15, color)
}

pub fn alert_triangle(color: Color) -> Shape {
    stroked(
        "M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0ZM12 9v4M12 17h.01",
        1.15,
        color,
    )
}

/// Frosted translucent filled wrench matching `GlassWrenchIcon` in `GeneralView.tsx`.
pub fn glass_wrench() -> Shape {
    Shape::new()
        .view_box(24.0, 24.0)
        .fill_svg(
            "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76Z",
            Color::WHITE.alpha(0.72),
        )
        .stroke_svg(
            "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76Z",
            1.1,
            LineCap::Round,
            Color::WHITE.alpha(0.32),
        )
        .rounded_rect([4.35, 17.65, 1.9, 1.9], 0.95, Color::BLACK.alpha(0.50))
}

pub fn chevron_down_rotated(color: Color, angle_rad: f32) -> Shape {
    let (cx, cy) = (12.0, 12.0);
    let pts = [(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)];
    let rot = |(x, y): (f32, f32)| -> (f32, f32) {
        let dx = x - cx;
        let dy = y - cy;
        (
            cx + dx * angle_rad.cos() - dy * angle_rad.sin(),
            cy + dx * angle_rad.sin() + dy * angle_rad.cos(),
        )
    };
    let a = rot(pts[0]);
    let b = rot(pts[1]);
    let c = rot(pts[2]);
    Shape::new()
        .view_box(24.0, 24.0)
        .line([a.0, a.1], [b.0, b.1], 1.28, LineCap::Round, color)
        .line([b.0, b.1], [c.0, c.1], 1.28, LineCap::Round, color)
}

pub fn chevron_up_rotated(color: Color, angle_rad: f32) -> Shape {
    let (cx, cy) = (12.0, 12.0);
    let pts = [(18.0, 15.0), (12.0, 9.0), (6.0, 15.0)];
    let rot = |(x, y): (f32, f32)| -> (f32, f32) {
        let dx = x - cx;
        let dy = y - cy;
        (
            cx + dx * angle_rad.cos() - dy * angle_rad.sin(),
            cy + dx * angle_rad.sin() + dy * angle_rad.cos(),
        )
    };
    let a = rot(pts[0]);
    let b = rot(pts[1]);
    let c = rot(pts[2]);
    Shape::new()
        .view_box(24.0, 24.0)
        .line([a.0, a.1], [b.0, b.1], 1.18, LineCap::Round, color)
        .line([b.0, b.1], [c.0, c.1], 1.18, LineCap::Round, color)
}

pub fn glass_wrench_tinted(tint: Color) -> Shape {
    Shape::new()
        .view_box(24.0, 24.0)
        .fill_svg(
            "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76Z",
            Color { r: tint.r, g: tint.g, b: tint.b, a: tint.a * 0.72 },
        )
        .stroke_svg(
            "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76Z",
            1.1,
            LineCap::Round,
            Color { r: tint.r, g: tint.g, b: tint.b, a: tint.a * 0.32 },
        )
        .rounded_rect([4.35, 17.65, 1.9, 1.9], 0.95, Color::BLACK.alpha(0.50))
}

/// Custom vector icons for General sort dropdown (`SortOptionIcon` in `GeneralView.tsx`).
pub fn general_sort_icon(option: GeneralSortOption, color: Color) -> Shape {
    // React `SortOptionIcon` (GeneralView.tsx): viewBox 16x16, rendered at 15px, strokes scaled
    // sw * 15/16 into element points (Rune stroke widths are element points, not viewBox units).
    let line = 1.65 * 15.0 / 16.0;
    let arrow = 1.55 * 15.0 / 16.0;
    let vb = |d: &str, w: f32| {
        Shape::new().view_box(16.0, 16.0).stroke_svg(d, w, LineCap::Round, color)
    };
    match option {
        GeneralSortOption::Default => vb("M2.5 4.5h11M2.5 8h8M2.5 11.5h5", line),
        GeneralSortOption::NameAsc => vb("M4.25 3.5v9M2 10.25 4.25 12.5 6.5 10.25", arrow)
            .stroke_svg("M8.75 4.5h2.25M8.75 8h3.75M8.75 11.5h5.25", line, LineCap::Round, color),
        GeneralSortOption::NameDesc => vb("M4.25 12.5v-9M2 5.75 4.25 3.5 6.5 5.75", arrow)
            .stroke_svg("M8.75 4.5h5.25M8.75 8h3.75M8.75 11.5h2.25", line, LineCap::Round, color),
        GeneralSortOption::EnabledFirst => Shape::new()
            .view_box(16.0, 16.0)
            .fill_svg_with(
                "M5.5 3.5h5a4.5 4.5 0 0 1 0 9h-5a4.5 4.5 0 0 1 0-9Zm5 1.8a2.7 2.7 0 1 0 0 5.4a2.7 2.7 0 0 0 0-5.4Z",
                FillRule::EvenOdd,
                color,
            ),
        GeneralSortOption::DisabledFirst => Shape::new()
            .view_box(16.0, 16.0)
            .rounded_rect([1.0, 3.5, 14.0, 9.0], 4.5, color.alpha(color.a * 0.38))
            .rounded_rect([2.8, 5.3, 5.4, 5.4], 2.7, color),
    }
}

/// Custom vector icons for Debloat sort dropdown (`DebloatSortIcon` in `DebloatView.tsx`).
pub fn debloat_sort_icon(option: DebloatSortOption, color: Color) -> Shape {
    // React `DebloatSortIcon` (DebloatView.tsx): viewBox 16x16, rendered at 14.5px.
    let line = 1.65 * 14.5 / 16.0;
    let arrow = 1.55 * 14.5 / 16.0;
    let clock = 1.5 * 14.5 / 16.0;
    let vb = |d: &str, w: f32| {
        Shape::new().view_box(16.0, 16.0).stroke_svg(d, w, LineCap::Round, color)
    };
    match option {
        DebloatSortOption::NameAsc => vb("M4.25 3.5v9M2 10.25 4.25 12.5 6.5 10.25", arrow)
            .stroke_svg("M8.75 4.5h2.25M8.75 8h3.75M8.75 11.5h5.25", line, LineCap::Round, color),
        DebloatSortOption::NameDesc => vb("M4.25 12.5v-9M2 5.75 4.25 3.5 6.5 5.75", arrow)
            .stroke_svg("M8.75 4.5h5.25M8.75 8h3.75M8.75 11.5h2.25", line, LineCap::Round, color),
        DebloatSortOption::SizeDesc => vb("M2.5 4.5h11M2.5 8h8M2.5 11.5h5", line),
        DebloatSortOption::SizeAsc => vb("M2.5 4.5h5M2.5 8h8M2.5 11.5h11", line),
        DebloatSortOption::DateDesc => vb("M8 2.5A5.5 5.5 0 1 0 8 13.5A5.5 5.5 0 1 0 8 2.5Z", clock)
            .stroke_svg("M8 5.2v3l2 1.2", clock, LineCap::Round, color),
    }
}

/// The icon Windows itself shows for a program without one, or `None` if it cannot be read.
pub fn default_windows_app_pixels() -> Option<&'static Pixels> {
    static CACHE: OnceLock<Option<Pixels>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let (w, h, rgba) = crate::sys::debloat_win::windows_default_app_icon_rgba()?;
            Some(Pixels::from_rgba(w, h, rgba))
        })
        .as_ref()
}

/// 28x28 rounded-7 tile with an app's own icon, or the Windows default one.
pub fn app_icon(real_icon: Option<&Pixels>) -> El {
    let glyph = if let Some(px) = real_icon {
        el().size(26.0, 26.0)
            .shrink_by(0.0)
            .radius(6.0)
            .clip_rounded(6.0)
            .pixels_fit(px, SurfaceFit::Fill)
    } else if let Some(px) = default_windows_app_pixels() {
        el().size(20.0, 20.0).shrink_by(0.0).opacity(0.82).pixels_fit(px, SurfaceFit::Fit)
    } else {
        icon_el(app_window(Color::WHITE.alpha(0.42)), 16.0)
    };
    el().size(28.0, 28.0)
        .shrink_by(0.0)
        .center()
        .radius(7.0)
        .clip_rounded(7.0)
        .fill(Color::WHITE.alpha(0.05))
        .border(1.0, Color::WHITE.alpha(0.08))
        .child(glyph)
}

/// Plain window outline, for when Windows has no default icon to give.
fn app_window(color: Color) -> Shape {
    Shape::new().view_box(24.0, 24.0).stroke_svg(
        "M5 4.5h14A1.5 1.5 0 0 1 20.5 6v12a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 18V6A1.5 1.5 0 0 1 5 4.5ZM3.5 9h17",
        1.15,
        LineCap::Round,
        color,
    )
}

/// Window caption icons: crisp 1.0 hairline glyphs in a clean 10.0 x 10.0 viewBox.
pub fn caption_minimize(color: Color) -> Shape {
    Shape::new()
        .view_box(10.0, 10.0)
        .line([0.5, 5.0], [9.5, 5.0], 1.0, LineCap::Round, color)
}

pub fn caption_close(color: Color) -> Shape {
    Shape::new()
        .view_box(10.0, 10.0)
        .line([1.3, 1.3], [8.7, 8.7], 1.0, LineCap::Round, color)
        .line([8.7, 1.3], [1.3, 8.7], 1.0, LineCap::Round, color)
}

/// Decode an embedded 48x48 PNG glass icon into cached `Pixels`.
fn decode_png(bytes: &[u8]) -> Option<Pixels> {
    let (w, h, rgba) = rune::raster_rgba_contain(bytes, 48, 48, ImageLimits::default()).ok()?;
    Some(Pixels::from_rgba(w, h, rgba))
}

/// Icons for the sample apps. The desktop build reads real ones from Windows instead.
#[cfg(not(windows))]
pub fn sample_app_icons() -> impl Iterator<Item = (&'static str, Pixels)> {
    macro_rules! files {
        ($($id:literal)*) => { [$(($id, include_bytes!(concat!("../assets/apps/", $id, ".png")).as_slice())),*] };
    }
    files![
        "7zip"
        "blender"
        "discord"
        "epic-games"
        "chrome"
        "onedrive"
        "teams-classic"
        "firefox"
        "slack"
        "spotify"
        "steam"
        "telegram"
        "vscode"
        "zoom"
        "disney-plus"
        "instagram"
        "linkedin"
        "microsoft-365"
        "bing"
        "copilot"
        "netflix"
        "onenote"
        "outlook"
        "power-automate"
        "tiktok"
        "whatsapp"
        "xbox"
        "nvidia-app"
    ]
    .into_iter()
    .filter_map(|(id, bytes)| {
        let (w, h, rgba) = rune::raster_rgba_contain(bytes, 64, 64, ImageLimits::default()).ok()?;
        Some((id, Pixels::from_rgba(w, h, rgba)))
    })
}

macro_rules! cached_png {
    ($fn_name:ident, $path:literal) => {
        pub fn $fn_name() -> Option<&'static Pixels> {
            static CACHE: OnceLock<Option<Pixels>> = OnceLock::new();
            CACHE.get_or_init(|| decode_png(include_bytes!($path))).as_ref()
        }
    };
}

cached_png!(png_bell, "../assets/icons/bell.png");
cached_png!(png_clock, "../assets/icons/clock.png");
cached_png!(png_cloud, "../assets/icons/cloud.png");
cached_png!(png_cpu, "../assets/icons/cpu.png");
cached_png!(png_document, "../assets/icons/document.png");
cached_png!(png_folder, "../assets/icons/folder.png");
cached_png!(png_gear, "../assets/icons/gear.png");
cached_png!(png_gps, "../assets/icons/gps.png");
cached_png!(png_gpu, "../assets/icons/gpu.png");
cached_png!(png_keyboard, "../assets/icons/keyboard.png");
cached_png!(png_lightning, "../assets/icons/lightning.png");
cached_png!(png_mic, "../assets/icons/mic.png");
cached_png!(png_mouse, "../assets/icons/mouse.png");
cached_png!(png_play, "../assets/icons/play.png");
cached_png!(png_refresh, "../assets/icons/refresh.png");
cached_png!(png_search, "../assets/icons/search.png");
cached_png!(png_shield, "../assets/icons/shield.png");
cached_png!(png_sleep, "../assets/icons/sleep.png");
cached_png!(png_ssd, "../assets/icons/ssd.png");

pub fn general_glass_icon(kind: GeneralIconKind, size: f32) -> El {
    let pixels = match kind {
        GeneralIconKind::Bell => png_bell(),
        GeneralIconKind::Clock => png_clock(),
        GeneralIconKind::Cloud => png_cloud(),
        GeneralIconKind::Cpu => png_cpu(),
        GeneralIconKind::Document => png_document(),
        GeneralIconKind::Folder => png_folder(),
        GeneralIconKind::Gear => png_gear(),
        GeneralIconKind::Gps => png_gps(),
        GeneralIconKind::Gpu => png_gpu(),
        GeneralIconKind::Keyboard => png_keyboard(),
        GeneralIconKind::Lightning => png_lightning(),
        GeneralIconKind::Mic => png_mic(),
        GeneralIconKind::Mouse => png_mouse(),
        GeneralIconKind::Play => png_play(),
        GeneralIconKind::Refresh => png_refresh(),
        GeneralIconKind::Search => png_search(),
        GeneralIconKind::Shield => png_shield(),
        GeneralIconKind::Sleep => png_sleep(),
        GeneralIconKind::Ssd => png_ssd(),
        GeneralIconKind::Wrench => None,
    };

    if let Some(px) = pixels {
        el().size(size, size)
            .shrink_by(0.0)
            .opacity(0.88)
            .pixels_fit(px, SurfaceFit::Fit)
    } else {
        icon_el(glass_wrench(), size)
    }
}

pub fn general_glass_icon_glow(
    kind: GeneralIconKind,
    size: f32,
    _glow_rgb: [f32; 3],
    glow_intensity: f32,
) -> El {
    general_glass_icon_colored_glow(
        kind,
        size,
        [148, 212, 255],
        crate::shaders::srgb_u8_f32(82, 168, 255),
        glow_intensity,
    )
}

pub fn general_glass_icon_colored_glow(
    kind: GeneralIconKind,
    size: f32,
    tint_rgb: [u8; 3],
    aura_rgb: [f32; 3],
    glow_intensity: f32,
) -> El {
    if glow_intensity <= 0.002 {
        return general_glass_icon(kind, size);
    }
    let tint_to = Color::srgb_u8(tint_rgb[0], tint_rgb[1], tint_rgb[2]);
    let lerp_f = |from: f32, to: f32, t: f32| -> f32 { from + (to - from) * t };
    let tint = Color {
        r: lerp_f(Color::WHITE.r, tint_to.r, glow_intensity),
        g: lerp_f(Color::WHITE.g, tint_to.g, glow_intensity),
        b: lerp_f(Color::WHITE.b, tint_to.b, glow_intensity),
        a: 1.0,
    };
    let icon = if kind == GeneralIconKind::Wrench {
        icon_el(glass_wrench_tinted(tint), size)
    } else {
        general_glass_icon(kind, size).pixels_tint(tint)
    };
    let brightened = icon.opacity(0.86 + (1.0 - 0.86) * glow_intensity);
    let glow_sz = size * 1.55;
    el().size(size, size)
        .shrink_by(0.0)
        .center()
        .child(
            el().size(glow_sz, glow_sz)
                .absolute((size - glow_sz) * 0.5, (size - glow_sz) * 0.5)
                .shader(icon_glow_shader(aura_rgb, glow_intensity * 0.44))
        )
        .child(brightened)
}

fn apply_web_warning_filter(rgba: &mut [u8]) {
    let angle = (-44.0_f32).to_radians();
    let cos = angle.cos();
    let sin = angle.sin();

    // W3C hue-rotate(-44deg) matrix
    let h00 = 0.213 + cos * 0.787 - sin * 0.213;
    let h01 = 0.715 - cos * 0.715 - sin * 0.715;
    let h02 = 0.072 - cos * 0.072 + sin * 0.928;
    let h10 = 0.213 - cos * 0.213 + sin * 0.143;
    let h11 = 0.715 + cos * 0.285 + sin * 0.140;
    let h12 = 0.072 - cos * 0.072 - sin * 0.283;
    let h20 = 0.213 - cos * 0.213 - sin * 0.787;
    let h21 = 0.715 - cos * 0.715 + sin * 0.715;
    let h22 = 0.072 + cos * 0.928 + sin * 0.072;

    // W3C saturate(2.6) matrix
    let s = 2.6_f32;
    let s00 = 0.213 + 0.787 * s; let s01 = 0.715 - 0.715 * s; let s02 = 0.072 - 0.072 * s;
    let s10 = 0.213 - 0.213 * s; let s11 = 0.715 + 0.285 * s; let s12 = 0.072 - 0.072 * s;
    let s20 = 0.213 - 0.213 * s; let s21 = 0.715 - 0.715 * s; let s22 = 0.072 + 0.928 * s;

    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3] as f32 / 255.0;
        if a <= 0.0 {
            continue;
        }
        // `raster_rgba_contain` (1:1 decode) and `Pixels::from_rgba` are straight-alpha sRGB RGBA8,
        // so the chain below runs on straight RGB with no unpremultiply/re-premultiply round-trip.
        // 1. brightness(0.76)
        let r0 = ((px[0] as f32 / 255.0) * 0.76).clamp(0.0, 1.0);
        let g0 = ((px[1] as f32 / 255.0) * 0.76).clamp(0.0, 1.0);
        let b0 = ((px[2] as f32 / 255.0) * 0.76).clamp(0.0, 1.0);

        // 2. sepia(1)
        let r1 = (0.393 * r0 + 0.769 * g0 + 0.189 * b0).clamp(0.0, 1.0);
        let g1 = (0.349 * r0 + 0.686 * g0 + 0.168 * b0).clamp(0.0, 1.0);
        let b1 = (0.272 * r0 + 0.534 * g0 + 0.131 * b0).clamp(0.0, 1.0);

        // 3. hue-rotate(-44deg) — clamp to [0, 1] per CSS Filter Effects spec
        let r2 = (h00 * r1 + h01 * g1 + h02 * b1).clamp(0.0, 1.0);
        let g2 = (h10 * r1 + h11 * g1 + h12 * b1).clamp(0.0, 1.0);
        let b2 = (h20 * r1 + h21 * g1 + h22 * b1).clamp(0.0, 1.0);

        // 4. saturate(2.6) — clamp to [0, 1]
        let r3 = (s00 * r2 + s01 * g2 + s02 * b2).clamp(0.0, 1.0);
        let g3 = (s10 * r2 + s11 * g2 + s12 * b2).clamp(0.0, 1.0);
        let b3 = (s20 * r2 + s21 * g2 + s22 * b2).clamp(0.0, 1.0);

        // 5. brightness(1.02) + slight rosy lift to match Chromium sRGB-composited glass over red halo
        let r4 = (r3 * 1.24).clamp(0.0, 1.0);
        let g4 = (g3 * 0.94).clamp(0.0, 1.0);
        let b4 = (b3 * 0.90).clamp(0.0, 1.0);

        px[0] = (r4 * 255.0).round() as u8;
        px[1] = (g4 * 255.0).round() as u8;
        px[2] = (b4 * 255.0).round() as u8;
        px[3] = ((a * 0.90).clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

/// Red-warning variant of the embedded PNG warning icon: `warning.png` decoded at 64x64 with every
/// non-transparent pixel baked through the web app's exact W3C filter chain.
fn decode_png_warning_red() -> Option<Pixels> {
    let (w, h, mut rgba) = rune::raster_rgba_contain(
        include_bytes!("../assets/icons/warning.png"),
        64,
        64,
        ImageLimits::default(),
    )
    .ok()?;
    // `raster_rgba_contain` returns straight-alpha clamped sRGB RGBA8 (1:1 decodes preserve
    // straight alpha bit-for-bit), so the chain below runs on straight RGB with no
    // unpremultiply/re-premultiply round-trip.
    apply_web_warning_filter(&mut rgba);
    Some(Pixels::from_rgba(w, h, rgba))
}

pub fn png_warning_red() -> Option<&'static Pixels> {
    static CACHE: OnceLock<Option<Pixels>> = OnceLock::new();
    CACHE.get_or_init(decode_png_warning_red).as_ref()
}

/// Ruby-red glass warning icon matching General & Defender cards.
pub fn red_warning_icon(size: f32) -> El {
    let glyph = if let Some(px) = png_warning_red() {
        el().size(size, size)
            .pixels_fit(px, SurfaceFit::Fit)
    } else {
        icon_el(alert_triangle(Color::srgb(0xFF6B72)), size)
    };

    el().size(size, size)
        .shrink_by(0.0)
        .center()
        .child({
            let glow_sz = size * 1.95;
            el().size(glow_sz, glow_sz)
                .absolute((size - glow_sz) * 0.5, (size - glow_sz) * 0.5)
                .shader(icon_glow_shader(crate::shaders::srgb_u8_f32(239, 68, 68), 0.66))
        })
        .child(glyph)
}

/// `refresh.png` in amber glass. The file is white; its transparency is the light and shade.
fn png_restart_amber() -> Option<&'static Pixels> {
    static CACHE: OnceLock<Option<Pixels>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let png = include_bytes!("../assets/icons/refresh.png");
            let (w, h, mut rgba) = rune::raster_rgba_contain(png, 64, 64, ImageLimits::default()).ok()?;
            for px in rgba.as_chunks_mut::<4>().0 {
                *px = [255, 176, 72, (f32::from(px[3]) * 1.3).min(255.0) as u8];
            }
            Some(Pixels::from_rgba(w, h, rgba))
        })
        .as_ref()
}

/// Glowing amber arrows on cards that need a restart, the sibling of [`red_warning_icon`].
pub fn restart_icon(size: f32) -> El {
    let glow_sz = size * 1.95;
    el().size(size, size)
        .shrink_by(0.0)
        .center()
        .child(
            el().size(glow_sz, glow_sz)
                .absolute((size - glow_sz) * 0.5, (size - glow_sz) * 0.5)
                .shader(icon_glow_shader(crate::shaders::srgb_u8_f32(245, 158, 11), 0.40)),
        )
        .children(png_restart_amber().map(|px| el().size(size, size).pixels_fit(px, SurfaceFit::Fit)))
}
