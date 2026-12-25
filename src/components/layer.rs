use bevy::prelude::*;

/// Marker + config for a scene background layer that participates in parallax.
#[derive(Component)]
pub struct SceneLayer {
    /// Parallax depth factor. 0.0 = no movement, 1.0 = moves 1:1 with mouse offset.
    /// Background layers ~0.3, midground ~0.6, foreground ~1.0.
    pub depth_factor: f32,
}

/// What the time of day does to a sprite: the wall gets darker at night than
/// the things inside the jar, so the garden stays readable.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum DayLight {
    Garden,
    Wall,
}
