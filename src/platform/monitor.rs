//! Shared monitor rectangle used by every platform backend.
//!
//! Coordinates are physical pixels in the OS virtual-screen space.

/// Axis-aligned monitor rectangle in physical pixels.
#[derive(Clone, Copy, Debug)]
pub struct MonitorBounds {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width in physical pixels.
    pub width: f32,
    /// Height in physical pixels.
    pub height: f32,
}

impl MonitorBounds {
    /// True when two rectangles match within a 2 px slack.
    /// Used to skip the active break monitor when placing secondary dim overlays.
    pub fn approx_eq(self, other: Self) -> bool {
        const SLACK: f32 = 2.0;
        (self.x - other.x).abs() < SLACK
            && (self.y - other.y).abs() < SLACK
            && (self.width - other.width).abs() < SLACK
            && (self.height - other.height).abs() < SLACK
    }
}
