//! Custom WGSL fragment shaders (`El::shader`) implementing Tear's signature
//! 6x6 ordered maze-dither fields, bufferbloat spectrum, dithered latency bars,
//! full-window optimization wave + perimeter rim glow, GPU spinner arc, and
//! living crimson/teal button ambiance.

use std::sync::OnceLock;

use rune::{Color, ElementShader, ShaderSpec};

/// Shared 6x6 ordered maze-dither WGSL helper used across Tear's dither surfaces.
const MAZE_COMMON: &str = r#"
fn hash2(p: vec2<f32>) -> f32 {
    let s = sin(p.x * 12.9898 + p.y * 78.233) * 43758.5453;
    return s - floor(s);
}

fn maze_cell(col: f32, row: f32) -> f32 {
    let tx = floor(col / 6.0);
    let ty = floor(row / 6.0);
    let qx = col - tx * 6.0;
    let qy = row - ty * 6.0;
    let d = select(abs(qx + qy - 5.0), abs(qx - qy), hash2(vec2<f32>(tx, ty)) < 0.5);
    var before: f32 = 34.0;
    var many: f32 = 2.0;
    if (d < 0.5) { before = 0.0; many = 6.0; }
    else if (d < 1.5) { before = 6.0; many = 10.0; }
    else if (d < 2.5) { before = 16.0; many = 8.0; }
    else if (d < 3.5) { before = 24.0; many = 6.0; }
    else if (d < 4.5) { before = 30.0; many = 4.0; }
    let mod4 = u32(max(qx, 0.0)) & 3u;
    var fourth: f32 = 0.75;
    if (mod4 == 0u) { fourth = 0.0; }
    else if (mod4 == 1u) { fourth = 0.5; }
    else if (mod4 == 2u) { fourth = 0.25; }
    return (before + many * fourth) / 36.0;
}

fn smooth_palette_5(t: f32) -> vec3<f32> {
    let c0 = vec3<f32>(96.0, 165.0, 250.0) / 255.0;  // #60A5FA CPU blue
    let c1 = vec3<f32>(94.0, 194.0, 166.0) / 255.0;  // #5EC2A6 GPU teal
    let c2 = vec3<f32>(125.0, 211.0, 252.0) / 255.0; // #7DD3FC crisp sky
    let c3 = vec3<f32>(157.0, 140.0, 240.0) / 255.0; // #9D8CF0 RAM lavender
    let c4 = vec3<f32>(129.0, 140.0, 248.0) / 255.0; // #818CF8 indigo
    let w = t - floor(t / 5.0) * 5.0;
    let i0 = u32(floor(w)) % 5u;
    let f = w - floor(w);
    let s = f * f * (3.0 - 2.0 * f);
    var a = c0;
    var b = c1;
    if (i0 == 1u) { a = c1; b = c2; }
    else if (i0 == 2u) { a = c2; b = c3; }
    else if (i0 == 3u) { a = c3; b = c4; }
    else if (i0 == 4u) { a = c4; b = c0; }
    return mix(a, b, s);
}
"#;

/// Home OptimizeCard full-bleed 6x6 maze-dither field.
/// Params:
/// - `0`: `charge` (0.0 idle .. 1.0 optimized)
/// - `1`: `sweep_env` (0.0 .. 1.0 active envelope)
/// - `2`: `sweep_pos` (-0.25 .. 1.35 horizontal crest)
pub fn optimize_dither_shader(charge: f32, sweep_env: f32, sweep_pos: f32) -> ElementShader {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let spec = SPEC.get_or_init(|| {
        let src = format!(
            r#"{MAZE_COMMON}
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {{
    let uv = in.uv;
    let size = max(u_rune.size, vec2<f32>(1.0));
    let pitch = 3.0;
    let col = floor(uv.x * size.x / pitch);
    let row = floor(uv.y * size.y / pitch);
    let place = maze_cell(col, row);

    let charge = clamp(rune_param(0u), 0.0, 1.0);
    let sweep_env = clamp(rune_param(1u), 0.0, 1.0);
    let sweep_pos = rune_param(2u);
    let t = u_rune.time;

    let cols = max(1.0, ceil(size.x / pitch));
    let rows = max(1.0, ceil(size.y / pitch));
    let nx = clamp((col + 0.5) / cols, 0.0, 1.0);
    let ny = clamp((row + 0.5) / rows, 0.0, 1.0);

    let ny_power = mix(1.95, 1.22, charge);
    let base_strength = mix(0.56, 0.88, charge);
    let base_alpha = mix(0.24, 0.34, charge);
    let height_alpha = mix(0.36, 0.44, charge);
    let palette_speed = 0.20;

    let drift = 0.08 * sin(nx * 5.6 - t * 0.92) + 0.05 * cos(nx * 10.2 + t * 0.60);
    let height_profile = pow(clamp(ny + drift * (1.0 - ny * 0.35), 0.0, 1.0), ny_power);
    if (height_profile < 0.025) {{
        return vec4<f32>(0.0);
    }}

    let shimmer = 0.86 + 0.14 * sin(nx * 5.8 - t * 1.1);
    let crest_dist = (nx - sweep_pos) / 0.22;
    let crest = sweep_env * exp(-crest_dist * crest_dist);

    let share = height_profile * (base_strength * shimmer + crest * 0.38);
    let lit = min(1.0, floor(share * 8.0 + place) / 8.0);
    if (lit <= 0.05) {{
        return vec4<f32>(0.0);
    }}

    let col_rgb = smooth_palette_5(nx * 2.9 + t * palette_speed + (1.0 - ny) * 0.38);
    let lift = crest * height_profile * 0.20;
    let cool = vec3<f32>(212.0, 232.0, 252.0) / 255.0;
    let out_rgb = mix(col_rgb, cool, lift);

    // Top-fade mask matching `.tear-graph-fade` so headline stays crisp.
    let top_fade = smoothstep(0.08, 0.56, ny);
    let alpha = min(0.88, lit * (base_alpha + height_profile * height_alpha + crest * 0.12)) * top_fade;
    return rune_from_srgb(vec4<f32>(out_rgb, alpha));
}}
"#
        );
        ShaderSpec::new(src)
    });

    ElementShader::new(spec)
        .with_clock()
        .uniform_f32(charge)
        .uniform_f32(sweep_env)
        .uniform_f32(sweep_pos)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeaturedAccent {
    Blue,
    Green,
    Crimson,
}

impl FeaturedAccent {
    pub const fn as_f32(self) -> f32 {
        match self {
            Self::Blue => 0.0,
            Self::Green => 1.0,
            Self::Crimson => 2.0,
        }
    }
}

/// FeaturedDitherField shader used on Power Plan (blue), NVIDIA Profile (NVIDIA green),
/// and Disable Defender (ruby-crimson), matching `FeaturedDitherField.tsx` 1:1.
/// Params:
/// - `0`: `accent` (0 = blue, 1 = NVIDIA green, 2 = crimson)
/// - `1`: `charge` (0.0 idle .. 1.0 active)
/// - `2`: `env0`, `3`: `pos0` (sweep slot 0)
/// - `4`: `env1`, `5`: `pos1` (sweep slot 1)
/// - `6`: `env2`, `7`: `pos2` (sweep slot 2)
pub fn featured_dither_shader(
    accent: FeaturedAccent,
    charge: f32,
    sweeps: [(f32, f32); 6],
) -> ElementShader {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let spec = SPEC.get_or_init(|| {
        let src = format!(
            r#"{MAZE_COMMON}
fn featured_color_4(kind: f32, t: f32) -> vec3<f32> {{
    let w = t - floor(t / 4.0) * 4.0;
    let i0 = u32(floor(w)) % 4u;
    let f = w - floor(w);
    let s = f * f * (3.0 - 2.0 * f);

    // Blue palette (Power Plan): #3B82F6, #60A5FA, #7DD3FC, #818CF8
    var c0 = vec3<f32>(59.0, 130.0, 246.0) / 255.0;
    var c1 = vec3<f32>(96.0, 165.0, 250.0) / 255.0;
    var c2 = vec3<f32>(125.0, 211.0, 252.0) / 255.0;
    var c3 = vec3<f32>(129.0, 140.0, 248.0) / 255.0;

    if (kind > 0.5 && kind < 1.5) {{
        // NVIDIA Green palette: #54A818, #76B900, #84CC16, #4ADE80
        c0 = vec3<f32>(84.0, 168.0, 24.0) / 255.0;
        c1 = vec3<f32>(118.0, 185.0, 0.0) / 255.0;
        c2 = vec3<f32>(132.0, 204.0, 22.0) / 255.0;
        c3 = vec3<f32>(74.0, 222.0, 128.0) / 255.0;
    }} else if (kind >= 1.5) {{
        // Crimson palette (Disable Defender): #B91C1C, #DC2626, #F43F5E, #EF4444
        c0 = vec3<f32>(185.0, 28.0, 28.0) / 255.0;
        c1 = vec3<f32>(220.0, 38.0, 38.0) / 255.0;
        c2 = vec3<f32>(244.0, 63.0, 94.0) / 255.0;
        c3 = vec3<f32>(239.0, 68.0, 68.0) / 255.0;
    }}

    if (i0 == 0u) {{ return mix(c0, c1, s); }}
    if (i0 == 1u) {{ return mix(c1, c2, s); }}
    if (i0 == 2u) {{ return mix(c2, c3, s); }}
    return mix(c3, c0, s);
}}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {{
    let uv = in.uv;
    let size = max(u_rune.size, vec2<f32>(1.0));
    let pitch = 3.0;
    let col = floor(uv.x * size.x / pitch);
    let row = floor(uv.y * size.y / pitch);
    let place = maze_cell(col, row);

    let kind = rune_param(0u);
    let charge = clamp(rune_param(1u), 0.0, 1.0);
    let t = u_rune.time;

    let cols = max(1.0, ceil(size.x / pitch));
    let rows = max(1.0, ceil(size.y / pitch));
    let nx = clamp((col + 0.5) / cols, 0.0, 1.0);
    let ny = clamp((row + 0.5) / rows, 0.0, 1.0);

    // Top 36% of card stays completely clear so header & descriptions read cleanly.
    if (ny < 0.36) {{
        return vec4<f32>(0.0);
    }}

    var phase_offset = 0.0;
    var crest_tint = vec3<f32>(219.0, 234.0, 254.0) / 255.0;
    if (kind > 0.5 && kind < 1.5) {{
        phase_offset = 2.1;
        crest_tint = vec3<f32>(220.0, 252.0, 231.0) / 255.0;
    }} else if (kind >= 1.5) {{
        phase_offset = 4.2;
        crest_tint = vec3<f32>(254.0, 205.0, 211.0) / 255.0;
    }}

    let ny_power = mix(2.85, 2.25, charge);
    let base_strength = mix(0.56, 0.78, charge);
    let base_alpha = mix(0.18, 0.25, charge);
    let height_alpha = mix(0.26, 0.34, charge);
    let palette_speed = 0.16;

    let drift = 0.065 * sin(nx * 5.2 - t * 0.78 + phase_offset) + 0.04 * cos(nx * 9.6 + t * 0.52 + phase_offset);
    let height_profile = pow(clamp(ny + drift * (1.0 - ny * 0.35), 0.0, 1.0), ny_power);
    if (height_profile < 0.025) {{
        return vec4<f32>(0.0);
    }}

    let shimmer = 0.88 + 0.12 * sin(nx * 5.4 - t * 0.95 + phase_offset);
    var crest = 0.0;
    for (var i = 0u; i < 6u; i = i + 1u) {{
        let env = clamp(rune_param(2u + i * 2u), 0.0, 1.0);
        let pos = rune_param(3u + i * 2u);
        if (env > 0.002) {{
            let d = (nx - pos) / 0.16;
            let c = env * exp(-d * d);
            crest = 1.0 - (1.0 - crest) * (1.0 - c);
        }}
    }}

    let share = height_profile * (base_strength * shimmer + crest * 0.42);
    let lit = min(1.0, floor(share * 8.0 + place) / 8.0);
    if (lit <= 0.05) {{
        return vec4<f32>(0.0);
    }}

    let rgb = featured_color_4(kind, nx * 2.4 + t * palette_speed + (1.0 - ny) * 0.35 + phase_offset);
    let lift = crest * height_profile * 0.24;
    let out_rgb = mix(rgb, crest_tint, lift);

    // Exact React bottom-anchored mask: 0.92 at bottom -> 0.58 at 32% -> 0.12 at 56% -> 0 at 74% from bottom
    let from_bottom = 1.0 - ny;
    var mask_v: f32 = 0.0;
    if (from_bottom <= 0.32) {{
        mask_v = mix(0.92, 0.58, from_bottom / 0.32);
    }} else if (from_bottom <= 0.56) {{
        mask_v = mix(0.58, 0.12, (from_bottom - 0.32) / 0.24);
    }} else if (from_bottom <= 0.74) {{
        mask_v = mix(0.12, 0.0, (from_bottom - 0.56) / 0.18);
    }}

    let alpha = min(0.68, lit * (base_alpha + height_profile * height_alpha + crest * 0.14)) * mask_v;
    return rune_from_srgb(vec4<f32>(out_rgb, alpha));
}}
"#
        );
        ShaderSpec::new(src)
    });

    ElementShader::new(spec)
        .with_clock()
        .uniform_f32(accent.as_f32())
        .uniform_f32(charge)
        .uniform_f32(sweeps[0].0)
        .uniform_f32(sweeps[0].1)
        .uniform_f32(sweeps[1].0)
        .uniform_f32(sweeps[1].1)
        .uniform_f32(sweeps[2].0)
        .uniform_f32(sweeps[2].1)
        .uniform_f32(sweeps[3].0)
        .uniform_f32(sweeps[3].1)
        .uniform_f32(sweeps[4].0)
        .uniform_f32(sweeps[4].1)
        .uniform_f32(sweeps[5].0)
        .uniform_f32(sweeps[5].1)
}

/// Smooth soft-Gaussian radial icon aura (used for the crimson warning glow and
/// cool-blue enabled tweak icon glow). Rendered strictly in sRGB via `rune_from_srgb`
/// so the glow stays vibrant and identical to CSS `blur()` + `drop-shadow()`.
/// Params: `0..=2`: `r, g, b` (0..1 sRGB), `3`: `intensity` (0..1)
pub fn icon_glow_shader(rgb: [f32; 3], intensity: f32) -> ElementShader {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let spec = SPEC.get_or_init(|| {
        let src = r#"
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = (in.uv - vec2<f32>(0.5, 0.5)) * 2.0;
    let r = length(p);
    if (r >= 1.0) {
        return vec4<f32>(0.0);
    }
    let intensity = clamp(rune_param(3u), 0.0, 1.0);
    if (intensity <= 0.002) {
        return vec4<f32>(0.0);
    }
    let rgb = vec3<f32>(rune_param(0u), rune_param(1u), rune_param(2u));
    let core = exp(-r * r * 6.5) * 0.52;
    let halo = exp(-r * r * 2.6) * 0.34;
    let edge_fade = 1.0 - smoothstep(0.70, 1.0, r);
    let alpha = clamp((core + halo) * edge_fade * intensity, 0.0, 0.85);
    if (alpha <= 0.002) {
        return vec4<f32>(0.0);
    }
    let out_rgb = mix(rgb, min(rgb * 1.25 + vec3<f32>(0.10), vec3<f32>(1.0)), core);
    return rune_from_srgb(vec4<f32>(out_rgb, alpha));
}
"#;
        ShaderSpec::new(src)
    });

    ElementShader::new(spec)
        .uniform_f32(rgb[0])
        .uniform_f32(rgb[1])
        .uniform_f32(rgb[2])
        .uniform_f32(intensity)
}

/// Home DiskCard storage bar segment 6x6 ordered maze-dither field, matching
/// BufferbloatSpectrumBar crisp 3px pixel-dither texture.
/// Params: `0..=2`: `r, g, b` (0..1 sRGB), `3`: `phase_offset`, `4`: `speed`
pub fn disk_segment_dither_shader(rgb: [f32; 3], phase_offset: f32, _active: bool) -> ElementShader {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let speed = 0.85;
    let spec = SPEC.get_or_init(|| {
        let src = format!(
            r#"{MAZE_COMMON}
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {{
    let uv = in.uv;
    let size = max(u_rune.size, vec2<f32>(1.0));
    let pitch = 3.0;
    let col = floor(uv.x * size.x / pitch);
    let row = floor(uv.y * size.y / pitch);
    let place = maze_cell(col, row);

    let cols = max(1.0, ceil(size.x / pitch));
    let rows = max(1.0, ceil(size.y / pitch));
    let nx = clamp((col + 0.5) / cols, 0.0, 1.0);
    let ny = clamp((row + 0.5) / rows, 0.0, 1.0);

    let base_rgb = vec3<f32>(rune_param(0u), rune_param(1u), rune_param(2u));
    let phase = rune_param(3u);
    let speed = rune_param(4u);
    let t = u_rune.time;

    let vertical_bell = sin(ny * 3.14159265);
    let wave = 0.62 + 0.24 * sin(nx * 6.0 - t * speed + ny * 2.0 + phase) + 0.14 * cos(nx * 10.5 + t * (speed * 0.65) + phase);
    let density = clamp((0.36 + (0.25 + nx * 0.45)) * (0.58 + vertical_bell * 0.42) * wave, 0.0, 1.0);
    let lit = min(1.0, floor(density * 7.0 + place) / 7.0);
    if (lit <= 0.08) {{
        return vec4<f32>(0.0);
    }}
    let lift = (1.0 - ny) * 0.16 + nx * 0.12;
    let out_rgb = mix(base_rgb, vec3<f32>(1.0), lift);
    let alpha = min(0.84, lit * (0.42 + vertical_bell * 0.40));
    return rune_from_srgb(vec4<f32>(out_rgb, alpha));
}}
"#
        );
        ShaderSpec::new(src)
    });

    ElementShader::new(spec)
        .with_clock()
        .uniform_f32(rgb[0])
        .uniform_f32(rgb[1])
        .uniform_f32(rgb[2])
        .uniform_f32(phase_offset)
        .uniform_f32(speed)
}

/// Networking BufferbloatSpectrumBar left chamber rose-violet maze dither.
/// Params: `0`: `speed` (0.70 idle, 1.55 running)
pub fn bufferbloat_spectrum_shader(_is_running: bool) -> ElementShader {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let spec = SPEC.get_or_init(|| {
        let src = format!(
            r#"{MAZE_COMMON}
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {{
    let uv = in.uv;
    let size = max(u_rune.size, vec2<f32>(1.0));
    let pitch = 3.0;
    let col = floor(uv.x * size.x / pitch);
    let row = floor(uv.y * size.y / pitch);
    let place = maze_cell(col, row);

    let speed = rune_param(0u);
    let t = u_rune.time;
    let cols = max(1.0, ceil(size.x / pitch));
    let rows = max(1.0, ceil(size.y / pitch));
    let nx = clamp((col + 0.5) / cols, 0.0, 1.0);
    let ny = clamp((row + 0.5) / rows, 0.0, 1.0);
    let vertical_bell = sin(ny * 3.14159265);

    let wave = 0.55
        + 0.28 * sin(nx * 6.5 - t * speed + ny * 2.2)
        + 0.17 * cos(nx * 11.4 + t * (speed * 0.7));
    let density = clamp((0.32 + nx * 0.54) * (0.52 + vertical_bell * 0.48) * wave, 0.0, 1.0);
    let lit = min(1.0, floor(density * 7.0 + place) / 7.0);
    if (lit <= 0.08) {{
        return vec4<f32>(0.0);
    }}

    let rgb = vec3<f32>(
        (168.0 + nx * 64.0) / 255.0,
        (86.0 + (1.0 - nx) * 44.0) / 255.0,
        (184.0 + (1.0 - nx) * 56.0) / 255.0
    );
    let alpha = min(0.76, lit * (0.28 + nx * 0.48));
    return rune_from_srgb(vec4<f32>(rgb, alpha));
}}
"#
        );
        ShaderSpec::new(src)
    });

    ElementShader::new(spec)
        .with_clock()
        .uniform_f32(0.95)
}

/// Networking LatencyBarsCard ordered pixel-dither fill per vertical bar.
/// Params: `0..=2`: `r, g, b` (0..1), `3`: `phase_offset`, `4`: `speed`
pub fn latency_dither_bar_shader(rgb: [f32; 3], phase_offset: f32, _active: bool) -> ElementShader {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let spec = SPEC.get_or_init(|| {
        let src = format!(
            r#"{MAZE_COMMON}
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {{
    let uv = in.uv;
    let size = max(u_rune.size, vec2<f32>(1.0));
    let pitch = 3.0;
    let col = floor(uv.x * size.x / pitch);
    let row = floor(uv.y * size.y / pitch);
    let place = maze_cell(col, row);

    let base_rgb = vec3<f32>(rune_param(0u), rune_param(1u), rune_param(2u));
    let phase = rune_param(3u);
    let speed = rune_param(4u);
    let t = u_rune.time;

    let cols = max(1.0, ceil(size.x / pitch));
    let rows = max(1.0, ceil(size.y / pitch));
    let nx = clamp((col + 0.5) / cols, 0.0, 1.0);
    let ny = clamp((row + 0.5) / rows, 0.0, 1.0);
    let top_weight = 1.0 - ny;

    let wave = 0.84 + 0.16 * sin(ny * 5.2 - t * speed + nx * 3.4 + phase);
    let density = clamp((0.18 + pow(top_weight, 0.78) * 0.80) * wave, 0.0, 1.0);
    let lit = min(1.0, floor(density * 7.0 + place) / 7.0);
    if (lit <= 0.08) {{
        return vec4<f32>(0.0);
    }}

    let lift = top_weight * 0.24;
    let out_rgb = mix(base_rgb, vec3<f32>(1.0), lift);
    let alpha = min(0.92, lit * (0.28 + top_weight * 0.64));
    return rune_from_srgb(vec4<f32>(out_rgb, alpha));
}}
"#
        );
        ShaderSpec::new(src)
    });

    ElementShader::new(spec)
        .with_clock()
        .uniform_f32(rgb[0])
        .uniform_f32(rgb[1])
        .uniform_f32(rgb[2])
        .uniform_f32(phase_offset)
        .uniform_f32(0.95)
}

/// Full-window undulating 6x6 maze-dither optimization wave + 7-lump rounded-rect
/// perimeter rim glow (`DitherWaveOverlay.tsx` 1:1 port, 3.5s total timeline).
/// Params:
/// - `0`: `elapsed_secs` (0.0 .. 3.5)
/// - `1`: `origin_x` (0..1)
/// - `2`: `origin_y` (0..1)
/// - `3`: `corner_radius` (logical px, e.g. 14.0)
pub fn dither_wave_overlay_shader(
    elapsed_secs: f32,
    origin_x: f32,
    origin_y: f32,
    corner_radius: f32,
) -> ElementShader {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let spec = SPEC.get_or_init(|| {
        let src = format!(
            r#"{MAZE_COMMON}
fn inside_rounded_rect(p: vec2<f32>, size: vec2<f32>, rad: f32) -> f32 {{
    let half = size * 0.5;
    let r = min(rad, min(half.x, half.y));
    let q = abs(p - half) - (half - vec2<f32>(r));
    let outside = length(max(q, vec2<f32>(0.0)));
    let inside = min(max(q.x, q.y), 0.0);
    return -(outside + inside - r);
}}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {{
    let uv = in.uv;
    let size = max(u_rune.size, vec2<f32>(1.0));
    let elapsed = max(rune_param(0u), 0.0);
    let origin = vec2<f32>(rune_param(1u), rune_param(2u)) * size;
    let corner_r = rune_param(3u);

    let wave_dur = 2.2;
    let clear_dur = 1.3;
    let total_dur = wave_dur + clear_dur;
    if (elapsed >= total_dur) {{
        return vec4<f32>(0.0);
    }}

    let pitch = 3.0;
    let col = floor(uv.x * size.x / pitch);
    let row = floor(uv.y * size.y / pitch);
    let place = maze_cell(col, row);

    let cols = max(1.0, ceil(size.x / pitch));
    let rows = max(1.0, ceil(size.y / pitch));
    let nx = clamp((col + 0.5) / cols, 0.0, 1.0);
    let ny = clamp((row + 0.5) / rows, 0.0, 1.0);
    let pos = (vec2<f32>(col, row) + vec2<f32>(0.5)) * pitch;
    let dvec = pos - origin;
    let dist = length(dvec);
    let ang = atan2(dvec.y, dvec.x);

    // Distance to farthest corner so the wave fully clears the entire window
    let c0 = length(vec2<f32>(0.0, 0.0) - origin);
    let c1 = length(vec2<f32>(size.x, 0.0) - origin);
    let c2 = length(vec2<f32>(0.0, size.y) - origin);
    let c3 = length(vec2<f32>(size.x, size.y) - origin);
    let max_reach = max(max(c0, c1), max(c2, c3)) + 160.0;

    let progress = clamp(elapsed / wave_dur, 0.0, 1.0);
    let eased = 1.0 - pow(1.0 - progress, 2.35);

    // Organic 3-harmonic wave front undulation
    let wobble = 26.0 * sin(ang * 3.0 - elapsed * 2.2)
        + 14.0 * cos(ang * 5.0 + elapsed * 1.7)
        + 8.0 * sin(ang * 8.0 - elapsed * 3.1);
    let front = eased * max_reach + wobble;

    let lead_w = 24.0;
    let trail_w = 132.0;
    let delta = dist - front;

    var wave_density: f32 = 0.0;
    var lead_mix: f32 = 0.0;
    if (progress < 1.0 && delta <= lead_w && delta >= -trail_w) {{
        if (delta >= 0.0) {{
            let k = 1.0 - delta / lead_w;
            wave_density = k * k * 0.96;
            lead_mix = k;
        }} else {{
            let k = 1.0 - (-delta) / trail_w;
            wave_density = pow(k, 1.55) * 0.82;
            lead_mix = smoothstep(0.72, 1.0, k) * 0.45;
        }}
        let wave_fade = 1.0 - smoothstep(0.78, 1.0, progress);
        wave_density = wave_density * wave_fade;
    }}

    // Luminous 7-lump rounded-rect window perimeter rim glow
    let inside = inside_rounded_rect(pos, size, corner_r);
    let perim_angle = atan2(pos.y - size.y * 0.5, pos.x - size.x * 0.5);
    let rim_lumps = 0.65
        + 0.20 * sin(perim_angle * 4.0 + elapsed * 1.1)
        + 0.15 * cos(perim_angle * 7.0 - elapsed * 1.5);
    let rim_depth = 34.0 * rim_lumps;

    // Rim illuminates once the expanding front reaches this perimeter pixel, then holds & clears
    let rim_wake = smoothstep(-28.0, 26.0, front - dist);
    let clear_t = clamp((elapsed - wave_dur) / clear_dur, 0.0, 1.0);
    let rim_clear = 1.0 - clear_t * clear_t * (3.0 - 2.0 * clear_t);

    var rim_density: f32 = 0.0;
    if (inside >= 0.0 && inside < rim_depth) {{
        let k = 1.0 - inside / rim_depth;
        rim_density = pow(k, 1.65) * 0.86 * rim_wake * rim_clear;
    }}

    let combined = clamp(max(wave_density, rim_density), 0.0, 1.0);
    if (combined <= 0.02) {{
        return vec4<f32>(0.0);
    }}

    let lit = min(1.0, floor(combined * 8.0 + place) / 8.0);
    if (lit <= 0.06) {{
        return vec4<f32>(0.0);
    }}

    let hue_t = nx * 2.2 + ny * 1.4 + elapsed * 0.55;
    let base_rgb = smooth_palette_5(hue_t);
    let frost_lead = vec3<f32>(228.0, 241.0, 255.0) / 255.0;
    let out_rgb = mix(base_rgb, frost_lead, clamp(lead_mix * 0.58 + rim_density * 0.18, 0.0, 0.72));

    let alpha = min(0.76, lit * (0.28 + combined * 0.54));
    return rune_from_srgb(vec4<f32>(out_rgb, alpha));
}}
"#
        );
        ShaderSpec::new(src)
    });

    ElementShader::new(spec)
        .uniform_f32(elapsed_secs)
        .uniform_f32(origin_x)
        .uniform_f32(origin_y)
        .uniform_f32(corner_radius)
}

/// GPU-animated 288° circular spinner arc matching `SpinnerArc` in `MorphStatusButton.tsx`
/// (`0.78s` per full revolution, smooth anti-aliased stroke with round caps).
pub fn spinner_arc_shader(color: Color) -> ElementShader {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let spec = SPEC.get_or_init(|| {
        let src = r#"
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let p = (in.uv - vec2<f32>(0.5, 0.5)) * 2.0;
    let r = length(p);
    let radius = 0.72;
    let half_w = 0.145;

    let ang = atan2(p.y, p.x);
    let rot = u_rune.time * 8.055; // 2*PI / 0.78s
    let rel = ang - rot;
    let wrapped = rel - floor(rel / 6.2831853) * 6.2831853;
    let arc_len = 5.0265; // ~288 degrees (0.8 * 2*PI)

    let ring_dist = abs(r - radius) - half_w;
    var cov = 0.0;

    if (wrapped <= arc_len) {
        cov = 1.0 - smoothstep(-0.06, 0.06, ring_dist);
    } else {
        // Round end caps at 0 and arc_len
        let c0 = vec2<f32>(cos(rot), sin(rot)) * radius;
        let c1 = vec2<f32>(cos(rot + arc_len), sin(rot + arc_len)) * radius;
        let cap_d = min(length(p - c0), length(p - c1)) - half_w;
        cov = 1.0 - smoothstep(-0.06, 0.06, cap_d);
    }

    if (cov <= 0.01) {
        return vec4<f32>(0.0);
    }

    let rgb = vec3<f32>(rune_param(0u), rune_param(1u), rune_param(2u));
    let alpha = cov * rune_param(3u);
    return rune_from_srgb(vec4<f32>(rgb, alpha));
}
"#;
        ShaderSpec::new(src)
    });

    ElementShader::new(spec)
        .with_clock()
        .uniform_f32(color.r)
        .uniform_f32(color.g)
        .uniform_f32(color.b)
        .uniform_f32(color.a)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmbientTone {
    Red,
    Teal,
}

/// Soft living drifting atmospheric wash inside active crimson (Uninstall) and
/// teal (Run Test) buttons, matching `MorphStatusButton.tsx` 1:1.
pub fn ambient_button_shader(tone: AmbientTone) -> ElementShader {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let spec = SPEC.get_or_init(|| {
        let src = r#"
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let t = u_rune.time;
    let c_base = vec3<f32>(rune_param(0u), rune_param(1u), rune_param(2u));
    let base_a = rune_param(3u);
    let c_a = vec3<f32>(rune_param(4u), rune_param(5u), rune_param(6u));
    let c_b = vec3<f32>(rune_param(7u), rune_param(8u), rune_param(9u));

    let p1 = vec2<f32>(0.32 + 0.22 * sin(t * 0.78), 0.48 + 0.16 * cos(t * 0.62));
    let p2 = vec2<f32>(0.70 + 0.20 * cos(t * 0.66), 0.54 + 0.18 * sin(t * 0.84));

    let d1 = length((uv - p1) * vec2<f32>(1.0, 2.2));
    let d2 = length((uv - p2) * vec2<f32>(1.0, 2.2));

    let g1 = exp(-d1 * d1 * 4.4);
    let g2 = exp(-d2 * d2 * 4.0);

    let alpha = clamp(base_a + g1 * 0.36 + g2 * 0.28, 0.0, 0.62);
    let weight = max(base_a + g1 * 0.36 + g2 * 0.28, 0.001);
    let rgb = (c_base * base_a + c_a * (g1 * 0.36) + c_b * (g2 * 0.28)) / weight;
    return rune_from_srgb(vec4<f32>(rgb, alpha));
}
"#;
        ShaderSpec::new(src)
    });

    // Exact React MorphStatusButton red/teal ambient colors
    let (base, base_a, a, b) = match tone {
        AmbientTone::Red => (
            srgb_u8_f32(239, 68, 68),
            0.11,
            srgb_u8_f32(248, 113, 113),
            srgb_u8_f32(185, 28, 28),
        ),
        AmbientTone::Teal => (
            srgb_u8_f32(56, 189, 248),
            0.09,
            srgb_u8_f32(56, 189, 248),
            srgb_u8_f32(52, 211, 153),
        ),
    };

    ElementShader::new(spec)
        .with_clock()
        .uniform_f32(base[0])
        .uniform_f32(base[1])
        .uniform_f32(base[2])
        .uniform_f32(base_a)
        .uniform_f32(a[0])
        .uniform_f32(a[1])
        .uniform_f32(a[2])
        .uniform_f32(b[0])
        .uniform_f32(b[1])
        .uniform_f32(b[2])
}

/// Convert `u8` sRGB triple to normalized `[f32; 3]` array for shader uniforms.
pub fn srgb_u8_f32(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

/// Apple Liquid Glass cursor-tracking specular rim refraction + subtle prismatic
/// edge dispersion and soft interior caustic sheen.
/// Params:
/// - `0`: `hx` (normalized cursor x in 0..1)
/// - `1`: `hy` (normalized cursor y in 0..1)
/// - `2`: `intensity` (0.0 .. 1.0 smooth damped hover envelope)
/// - `3`: `radius` (corner radius in logical px, e.g. 12.0 for cards, 8.0 for buttons)
pub fn liquid_glass_hover_shader(hx: f32, hy: f32, intensity: f32, radius: f32) -> ElementShader {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    let spec = SPEC.get_or_init(|| {
        let src = r#"
fn sd_rounded_rect(p: vec2<f32>, size: vec2<f32>, r: f32) -> f32 {
    let half = size * 0.5;
    let rr = min(r, min(half.x, half.y));
    let q = abs(p - half) - (half - vec2<f32>(rr));
    let outside = length(max(q, vec2<f32>(0.0)));
    let inside = min(max(q.x, q.y), 0.0);
    return outside + inside - rr;
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let size = max(u_rune.size, vec2<f32>(1.0));

    let p = uv * size;

    let cursor = vec2<f32>(rune_param(0u), rune_param(1u)) * size;

    let intensity = clamp(rune_param(2u), 0.0, 1.0);
    let radius_p = rune_param(3u);

    if (intensity <= 0.002) {
        return vec4<f32>(0.0);
    }

    let edge_dist = -sd_rounded_rect(p, size, radius_p);
    if (edge_dist < 0.0 || edge_dist > 7.5) {
        return vec4<f32>(0.0);
    }

    let focus_r = clamp(min(size.x, size.y) * 0.95, 36.0, 145.0);
    let d_cur = length(p - cursor);
    let focus = exp(-pow(d_cur / focus_r, 2.0));
    let hot_focus = exp(-pow(d_cur / (focus_r * 0.48), 2.0));

    let crisp_rim = smoothstep(0.0, 0.55, edge_dist) * (1.0 - smoothstep(0.95, 2.15, edge_dist));
    let bevel_glow = smoothstep(0.0, 0.8, edge_dist) * exp(-max(edge_dist - 0.8, 0.0) * 0.52);

    let ang = atan2(p.y - cursor.y, p.x - cursor.x);
    let prism = vec3<f32>(
        0.91 + 0.09 * cos(ang),
        0.95 + 0.05 * cos(ang - 1.55),
        0.99 + 0.01 * cos(ang + 1.85),
    );
    let hot_white = vec3<f32>(0.97, 0.985, 1.0);
    let rim_rgb = mix(prism, hot_white, hot_focus * 0.55);

    let rim_alpha = crisp_rim * (0.10 + 0.62 * focus + 0.16 * hot_focus) * intensity;
    let halo_alpha = bevel_glow * (0.025 + 0.14 * focus) * intensity;
    let total_alpha = clamp(rim_alpha + halo_alpha, 0.0, 0.78);

    if (total_alpha <= 0.002) {
        return vec4<f32>(0.0);
    }
    return rune_from_srgb(vec4<f32>(rim_rgb, total_alpha));
}
"#;
        ShaderSpec::new(src)
    });

    ElementShader::new(spec)
        .uniform_f32(hx)
        .uniform_f32(hy)
        .uniform_f32(intensity)
        .uniform_f32(radius)
}

/// Every custom shader, compiled in the background at launch. Otherwise each one compiles when
/// it first appears, which shows as a stutter on the first hover, menu or button press.
pub fn all_specs() -> Vec<ShaderSpec> {
    [
        optimize_dither_shader(0.0, 0.0, 0.0),
        featured_dither_shader(FeaturedAccent::Blue, 0.0, [(0.0, 0.0); 6]),
        icon_glow_shader([0.0; 3], 0.0),
        disk_segment_dither_shader([0.0; 3], 0.0, false),
        bufferbloat_spectrum_shader(false),
        latency_dither_bar_shader([0.0; 3], 0.0, false),
        dither_wave_overlay_shader(0.0, 0.0, 0.0, 0.0),
        spinner_arc_shader(Color::WHITE),
        ambient_button_shader(AmbientTone::Red),
        liquid_glass_hover_shader(0.0, 0.0, 0.0, 0.0),
    ]
    .map(|shader| shader.spec().clone())
    .to_vec()
}
