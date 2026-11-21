//! Small palette of app-specific colors.
//!
//! Layout chrome and controls use the theme provided by `gpui-component`;
//! these are only for the custom-drawn piece map and activity marks.

use gpui_kit::{Rgba, rgb};

pub fn surface() -> Rgba {
    rgb(0x17181C)
}

pub fn surface_raised() -> Rgba {
    rgb(0x1E2026)
}

pub fn canvas_track() -> Rgba {
    rgb(0x141519)
}

pub fn piece_missing() -> Rgba {
    rgb(0x262931)
}

pub fn piece_in_flight() -> Rgba {
    rgb(0xF5A524)
}

pub fn piece_have() -> Rgba {
    rgb(0x3DD68C)
}

pub fn piece_verifying() -> Rgba {
    rgb(0x7C9CFF)
}

pub fn piece_invalid() -> Rgba {
    rgb(0xFF6B6B)
}

pub fn hover_ring() -> Rgba {
    rgb(0xF4F6FB)
}
