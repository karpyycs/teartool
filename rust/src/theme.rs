//! Tear visual design tokens: obsidian surfaces, crystal-glass gradients,
//! typography with tabular figures, and layout geometry constants.

use std::f32::consts::PI;

use rune::{Color, Shadow, TextStyle};

/// Default window dimensions matching the Tear desktop frame.
pub const WINDOW_W: f32 = 900.0;
pub const WINDOW_H: f32 = 680.0;
pub const WINDOW_MIN_W: f32 = 420.0;
pub const WINDOW_MIN_H: f32 = 300.0;
pub const WINDOW_RADIUS: f32 = 8.0;

pub const SIDEBAR_W: f32 = 220.0;
pub const TITLEBAR_H: f32 = 36.0;
pub const CARD_RADIUS: f32 = 12.0;

/// Core Tear palette.
pub const BG_OBSIDIAN: Color = Color { r: 0.0021246888, g: 0.0021246888, b: 0.0021246888, a: 1.0 };
pub const BG_SIDEBAR_TINT: Color = Color { r: 0.0021246888, g: 0.0021246888, b: 0.0021246888, a: 0.4509804 }; // #070707 @ ~45% over Glass material
pub const BG_SUBTLE_TRACK: Color = Color { r: 0.004024717, g: 0.004024717, b: 0.004024717, a: 1.0 };
pub const BG_BUTTON_DARK_HOVER: Color = Color { r: 0.012286487, g: 0.012286487, b: 0.012286487, a: 1.0 };

/// Tactile graphite TearSwitch palette (matching `TearSwitch.tsx`).
pub const SWITCH_TRACK_ON: Color = Color { r: 0.015996292, g: 0.015996292, b: 0.015996292, a: 1.0 };
pub const SWITCH_TRACK_ON_HOVER: Color = Color { r: 0.02415763, g: 0.02415763, b: 0.02415763, a: 1.0 };
pub const SWITCH_TRACK_OFF: Color = Color { r: 0.00699541, g: 0.00699541, b: 0.00699541, a: 1.0 };
pub const SWITCH_TRACK_OFF_HOVER: Color = Color { r: 0.009721218, g: 0.009721218, b: 0.009721218, a: 1.0 };
pub const SWITCH_KNOB_ON: Color = Color { r: 0.7835379, g: 0.7835379, b: 0.7835379, a: 1.0 };
pub const SWITCH_KNOB_OFF: Color = Color { r: 0.20863685, g: 0.20863685, b: 0.20863685, a: 1.0 };

/// Semantic metric accents (kept cohesive across Home, Networking, Debloating, Services).
pub const ACCENT_CPU: Color = Color { r: 0.11697067, g: 0.37626222, b: 0.9559735, a: 1.0 };
pub const ACCENT_CPU_FILL: Color = Color { r: 0.043735027, g: 0.22322798, b: 0.92158204, a: 1.0 };
pub const ACCENT_GPU: Color = Color { r: 0.111932434, g: 0.5394796, b: 0.3813261, a: 1.0 };
pub const ACCENT_GPU_FILL: Color = Color { r: 0.034339808, g: 0.39157256, b: 0.2581829, a: 1.0 };
pub const ACCENT_RAM: Color = Color { r: 0.33716366, g: 0.26225072, b: 0.8713672, a: 1.0 };
pub const ACCENT_RAM_FILL: Color = Color { r: 0.20155624, g: 0.13843162, b: 0.76052463, a: 1.0 };

pub const ACCENT_TEMP_CPU_STROKE: Color = Color { r: 0.92158204, g: 0.79129803, b: 0.74540436, a: 1.0 };
pub const ACCENT_TEMP_CPU_FILL: Color = Color { r: 0.8631573, g: 0.56471163, b: 0.47932023, a: 1.0 };
pub const ACCENT_TEMP_GPU_STROKE: Color = Color { r: 0.9130987, g: 0.8549927, b: 0.7304609, a: 1.0 };
pub const ACCENT_TEMP_GPU_FILL: Color = Color { r: 0.83076996, g: 0.701102, b: 0.46778384, a: 1.0 };

pub const ACCENT_AMBER: Color = Color { r: 0.9130987, g: 0.47932023, b: 0.13563335, a: 1.0 };
pub const ACCENT_PARTIAL: Color = Color { r: 0.9646863, g: 0.5209957, b: 0.017641952, a: 1.0 };
pub const ACCENT_DISABLED_OK: Color = Color { r: 0.034339808, g: 0.6514057, b: 0.31854683, a: 1.0 };
pub const ACCENT_DANGER: Color = Color { r: 1.0, g: 0.14702728, b: 0.1682694, a: 1.0 };
pub const ACCENT_RED_SOFT: Color = Color { r: 0.9386859, g: 0.16513222, b: 0.16513222, a: 1.0 };
pub const ACCENT_ORANGE: Color = Color { r: 0.9646863, g: 0.2874409, b: 0.045186203, a: 1.0 };
pub const ACCENT_MAGENTA: Color = Color { r: 0.6938719, g: 0.06124607, b: 0.8631573, a: 1.0 };

/// Borders and hairlines.
pub const BORDER_SIDEBAR_DIV: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.05882353 }; // 0.06
pub const BORDER_CARD: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.078431375 }; // 0.08 (exact tear-glass-v2)
pub const BORDER_CARD_HOVER: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.11372549 }; // 0.115 (exact tear-glass-v2:hover)
pub const BORDER_CONTROL: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.09411765 }; // ~0.095
pub const BORDER_CONTROL_HOVER: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.16470589 }; // ~0.165

/// Text hierarchy.
pub const TEXT_PRIMARY: Color = Color::WHITE;
pub const TEXT_TITLE: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.9254902 }; // 0.925
pub const TEXT_MUTED: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.5686275 }; // 0.57
pub const TEXT_DIM: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.4627451 }; // 0.46
pub const TEXT_SUBTLE: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.36078432 }; // 0.36

/// Tear crystal-glass v2 diagonal sheen (`138deg` CSS convention, zero top white glow).
/// Matches `.tear-glass-v2` in `index.css` 1:1 over `#070707` obsidian canvas.
pub const CARD_GRADIENT_ANGLE: f32 = 138.0 * PI / 180.0;
pub const CARD_GRADIENT_STOPS: [(f32, Color); 4] = [
    (0.0, Color { r: 1.0, g: 1.0, b: 1.0, a: 0.03137255 }),  // rgba(255,255,255,0.032)
    (0.38, Color { r: 1.0, g: 1.0, b: 1.0, a: 0.011764706 }), // rgba(255,255,255,0.010)
    (0.68, Color { r: 1.0, g: 1.0, b: 1.0, a: 0.003921569 }), // rgba(255,255,255,0.004)
    (1.0, Color { r: 1.0, g: 1.0, b: 1.0, a: 0.015686275 }),  // rgba(255,255,255,0.014)
];

/// Frosted glass button vertical gradient (`from-white/[0.085] via-white/[0.05] to-white/[0.04]`).
pub const BUTTON_GLASS_STOPS: [(f32, Color); 3] = [
    (0.0, Color { r: 1.0, g: 1.0, b: 1.0, a: 0.085 }),
    (0.5, Color { r: 1.0, g: 1.0, b: 1.0, a: 0.050 }),
    (1.0, Color { r: 1.0, g: 1.0, b: 1.0, a: 0.040 }),
];

pub const CARD_INSET_BOTTOM_SHADOW: Shadow = Shadow {
    x: 0.0,
    y: -1.0,
    blur: 0.0,
    spread: 0.0,
    color: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.019607844 }, // inset 0 -1px 0 rgba(255,255,255,0.02)
    inset: true,
};

pub const CARD_SHADOW: Shadow = Shadow {
    x: 0.0,
    y: 12.0,
    blur: 30.0,
    spread: 0.0,
    color: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.47843137 }, // 0 12px 30px rgba(0,0,0,0.48)
    inset: false,
};

pub const BUTTON_INSET_BOTTOM_SHADOW: Shadow = Shadow {
    x: 0.0,
    y: -1.0,
    blur: 0.0,
    spread: 0.0,
    color: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.023529412 }, // inset 0 -1px 0 rgba(255,255,255,0.025)
    inset: true,
};

pub const BUTTON_SHADOW: Shadow = Shadow {
    x: 0.0,
    y: 4.0,
    blur: 14.0,
    spread: 0.0,
    color: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.45882353 }, // 0 4px 14px rgba(0,0,0,0.46)
    inset: false,
};

/// Typography helpers (all numeric readouts use tabular numerals `'tnum' 1`).
pub const fn font_sans(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}

pub const fn font_tnum(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).features("'tnum' 1")
}

pub const FONT_NAV: TextStyle = TextStyle::new(13.0, 500.0).tracking(-0.12);
pub const FONT_METRIC_LG: TextStyle = TextStyle::new(21.0, 600.0)
    .lh(21.0)
    .tracking(-0.42)
    .features("'tnum' 1");
pub const FONT_METRIC_MD: TextStyle = TextStyle::new(19.0, 600.0)
    .lh(21.8)
    .tracking(-0.45)
    .features("'tnum' 1");
pub const FONT_METRIC_SM: TextStyle = TextStyle::new(18.0, 600.0)
    .lh(18.0)
    .tracking(-0.42)
    .features("'tnum' 1");
pub const FONT_GRADE: TextStyle = TextStyle::new(28.0, 600.0)
    .lh(28.0)
    .tracking(-0.8)
    .features("'tnum' 1");
pub const FONT_CARD_TITLE: TextStyle = TextStyle::new(14.0, 600.0).lh(16.0).tracking(-0.2);
pub const FONT_CARD_HEADER: TextStyle = TextStyle::new(13.5, 500.0).lh(16.0).tracking(-0.2);
pub const FONT_ROW_TITLE: TextStyle = TextStyle::new(13.0, 500.0).lh(16.0).tracking(-0.12);
pub const FONT_BODY: TextStyle = TextStyle::new(12.0, 400.0).lh(18.0);
pub const FONT_CONTROL: TextStyle = TextStyle::new(12.5, 500.0).lh(15.0);
pub const FONT_BUTTON: TextStyle = TextStyle::new(11.5, 500.0).lh(14.0).features("'tnum' 1");
pub const FONT_BUTTON_MD: TextStyle = TextStyle::new(12.0, 500.0).lh(14.0).features("'tnum' 1");
pub const FONT_STATUS_BOLD: TextStyle = TextStyle::new(13.0, 700.0)
    .lh(15.0)
    .tracking(-0.2)
    .features("'tnum' 1");
pub const FONT_CAPTION: TextStyle = TextStyle::new(11.5, 500.0).lh(14.0).features("'tnum' 1");
/// "Needs a restart" on General cards.
pub const RESTART: Color = Color { r: 0.9131, g: 0.5520, b: 0.1559, a: 1.0 };
pub const FONT_MICRO: TextStyle = TextStyle::new(11.0, 400.0).lh(13.0).features("'tnum' 1");
pub const FONT_UPPER_LABEL: TextStyle = TextStyle::new(11.0, 500.0).lh(12.0).tracking(0.45);
