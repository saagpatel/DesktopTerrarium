//! How the drawn plants sit in the scene: size, camera and place on the soil.

use crate::art::raster::{render, Picture, View};
use crate::art::succulent::GOLDEN_ANGLE_DEGREES;
use crate::art::{fern, moss, scene, succulent};
use crate::components::PlantSpecies;
use bevy::prelude::*;

/// Pictures hold two pixels per point, enough for a Retina screen.
pub const PIXELS_PER_POINT: f32 = 2.0;

/// Three weeks at four active hours a day.
const FULL_GROWTH_SECS: f64 = 21.0 * 4.0 * 3600.0;

/// Where each slot's plant meets the soil, in points from the middle.
pub const PLANT_SLOTS: [(f32, f32); 3] = [(-112.0, -62.0), (-10.0, -138.0), (150.0, -84.0)];

pub fn age_after(active_secs: f64) -> f32 {
    (active_secs / FULL_GROWTH_SECS).clamp(0.0, 1.0) as f32
}

pub fn active_secs_after(days: f64) -> f64 {
    days.max(0.0) * FULL_GROWTH_SECS / 21.0
}

pub struct Framing {
    /// Points.
    pub size: Vec2,
    /// The point that touches the soil, as fractions from the top left.
    pub foot: Vec2,
    elevation: f32,
    points_per_unit: f32,
    waxiness: f32,
}

pub fn framing(species: PlantSpecies) -> Framing {
    let (size, foot, elevation, points_per_unit, waxiness) = match species {
        PlantSpecies::Fern => ((420.0, 320.0), 0.84, 0.36, 168.0, 0.25),
        PlantSpecies::Moss => ((300.0, 170.0), 0.60, 0.42, 104.0, 0.0),
        // Tipped towards the viewer, so the spirals can be seen from the side.
        PlantSpecies::Succulent => ((260.0, 200.0), 0.62, 0.66, 92.0, 1.0),
    };
    Framing {
        size: size.into(),
        foot: Vec2::new(0.5, foot),
        elevation,
        points_per_unit,
        waxiness,
    }
}

pub fn draw_plant(species: PlantSpecies, seed: u64, age: f32, pixels_per_point: f32) -> Picture {
    let frame = framing(species);
    let mesh = match species {
        PlantSpecies::Fern => fern::fern(age, seed),
        PlantSpecies::Moss => moss::moss(age, seed),
        PlantSpecies::Succulent => succulent::succulent(age, seed, GOLDEN_ANGLE_DEGREES),
    };
    let view = View {
        width: (frame.size.x * pixels_per_point) as usize,
        height: (frame.size.y * pixels_per_point) as usize,
        elevation: frame.elevation,
        scale: frame.points_per_unit * pixels_per_point,
        origin: frame.foot.into(),
        ground_shadow: 0.55,
    };
    render(&mesh, &view, frame.waxiness)
}

/// One of the still parts of the scene. Drawn once, at startup.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Still {
    Backdrop,
    GlassBack,
    Soil,
    GlassFront,
}

impl Still {
    pub const ALL: [Still; 4] = [
        Still::Backdrop,
        Still::GlassBack,
        Still::Soil,
        Still::GlassFront,
    ];

    pub fn draw(self, seed: u64, pixels_per_point: f32) -> Picture {
        match self {
            Still::Backdrop => scene::backdrop(pixels_per_point),
            Still::GlassBack => scene::glass_back(pixels_per_point),
            Still::Soil => scene::soil(seed, pixels_per_point),
            Still::GlassFront => scene::glass_front(pixels_per_point),
        }
    }

    /// Size and height of the middle, in points.
    pub fn place(self) -> (Vec2, f32) {
        match self {
            Still::Soil => (
                Vec2::new(scene::SOIL_WIDTH, scene::SOIL_HEIGHT),
                scene::SOIL_MIDDLE,
            ),
            _ => (Vec2::new(scene::WIDTH, scene::HEIGHT), 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plant_takes_twenty_one_four_hour_days() {
        assert_eq!(age_after(0.0), 0.0);
        assert!((age_after(302_400.0 / 2.0) - 0.5).abs() < 1e-6);
        assert_eq!(age_after(302_400.0), 1.0);
        assert_eq!(age_after(1e12), 1.0);
        assert!((age_after(active_secs_after(7.0)) - 1.0 / 3.0).abs() < 1e-6);
    }

    #[test]
    fn grown_plants_stay_inside_their_pictures() {
        for species in [
            PlantSpecies::Fern,
            PlantSpecies::Moss,
            PlantSpecies::Succulent,
        ] {
            for seed in 0..12 {
                let picture = draw_plant(species, seed, 1.0, 0.5);
                let (w, h) = (picture.width, picture.height);
                let clear = |x: usize, y: usize| picture.rgba[(y * w + x) * 4 + 3] < 40;
                assert!((0..w).all(|x| clear(x, 0)), "{species:?} {seed} top");
                assert!(
                    (0..h).all(|y| clear(0, y) && clear(w - 1, y)),
                    "{species:?} {seed} side"
                );
            }
        }
    }
}
