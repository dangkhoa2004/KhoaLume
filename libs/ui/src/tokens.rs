//! Shared control dimensions in DIPs and composition motion presets.
//! Colors which follow the desktop are resolved by khoalume_core::color::Theme.
use khoalume_core::color::{Color, WHITE};

pub const CONTROL_HEIGHT: f32 = 28.0;
pub const CONTROL_INSET: f32 = 11.0;
pub const CONTROL_RADIUS: f32 = 9.0;
pub const LABEL_SIZE: f32 = 13.0;
pub const LABEL_WEIGHT: u32 = 600;
pub const CONTROL_FILL: Color = WHITE.alpha(0.12);
pub const CONTROL_HOVER: Color = WHITE.alpha(0.18);
pub const SHADOW_SMALL: [f32; 4] = [20.0, 14.0, 20.0, 22.0];
pub const SHADOW_LARGE: [f32; 4] = [64.0, 38.0, 64.0, 90.0];

/// Period in seconds and damping ratio used by the native spring.
pub mod motion {
    pub const PRESS: (f32, f32) = (0.24, 0.86);
    pub const SLIDE: (f32, f32) = (0.34, 0.74);
    /// Bám con trỏ: đủ nhanh để không trễ, tắt tới hạn nên không bao giờ nảy.
    pub const TRACK: (f32, f32) = (0.16, 1.0);
    pub const FOLLOW: (f32, f32) = (0.50, 0.84);
    pub const OPEN: (f32, f32) = (0.50, 0.76);
    pub const CLOSE: (f32, f32) = (0.34, 1.0);
}
