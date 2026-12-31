//! Colours and metrics of the procedural Eiketsuden-style UI.

use macroquad::color::Color;

const fn rgb(hex: u32) -> Color {
    Color::from_hex(hex)
}

const fn rgba(hex: u32, a: f32) -> Color {
    Color::from_hex(hex).with_alpha(a)
}

/// Letterbox around the canvas.
pub const LETTERBOX: Color = rgb(0x040302);
/// Plain screen background.
pub const BACKGROUND: Color = rgb(0x120d08);

// Window body: dark lacquer vertical gradient.
pub const WIN_TOP: Color = rgb(0x251b0e);
pub const WIN_BOTTOM: Color = rgb(0x100d09);
// Darker variant for inner panels and inactive windows.
pub const PANEL_TOP: Color = rgb(0x201708);
pub const PANEL_BOTTOM: Color = rgb(0x100b07);
// Bevelled frame.
pub const BORDER_OUTER: Color = rgb(0x1c0c05);
pub const BORDER_LIGHT: Color = rgb(0xdcad59);
pub const BORDER_MID: Color = rgb(0x855324);
pub const BORDER_INNER: Color = rgb(0x462609);
pub const WINDOW_SHADOW: Color = rgba(0x000000, 0.45);

// Selection highlight.
pub const CURSOR_TOP: Color = rgba(0x9d7234, 0.58);
pub const CURSOR_BOTTOM: Color = rgba(0x4a3010, 0.08);
pub const CURSOR_IDLE: Color = rgba(0x7a541a, 0.35);
pub const CURSOR_ARROW: Color = rgb(0xffe27a);

// Text.
pub const TEXT: Color = rgb(0xfdeed4);
pub const TEXT_DIM: Color = rgb(0xccb489);
pub const TEXT_DISABLED: Color = rgb(0x8f806f);
pub const TEXT_ACCENT: Color = rgb(0xf5d06a);
pub const TEXT_NAME: Color = rgb(0xffe39a);
pub const TEXT_GOOD: Color = rgb(0x8ef0a0);
pub const TEXT_BAD: Color = rgb(0xff8a7a);
pub const TEXT_SHADOW: Color = rgba(0x000000, 0.7);

// Gauges.
pub const GAUGE_BG: Color = rgb(0x201407);
pub const GAUGE_FRAME: Color = rgb(0x02040f);
pub const HP_HIGH: Color = rgb(0x52d86a);
pub const HP_MID: Color = rgb(0xf0c940);
pub const HP_LOW: Color = rgb(0xf0563e);
pub const MP: Color = rgb(0x4ea6ff);
pub const EXP: Color = rgb(0xf5b83d);
pub const MORALE: Color = rgb(0xd77cff);

/// Thickness of the bevelled window frame.
pub const BORDER: f32 = 3.0;
/// Distance from the window edge to its content.
pub const PADDING: f32 = 6.0;
/// Height of a menu row.
pub const ROW_HEIGHT: f32 = 16.0;
