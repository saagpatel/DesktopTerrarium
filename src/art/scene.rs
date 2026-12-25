//! The jar, its soil and the wall behind it. Everything shares one camera, so
//! the plants stand on the soil instead of floating in front of it.

use super::math::Vec3;
use super::raster::{hex, render, to_srgb, Mesh, Picture, View};
use super::{smoothstep, Dice};
use std::f32::consts::PI;

/// Window size the scene is composed for, in points.
pub const WIDTH: f32 = 800.0;
pub const HEIGHT: f32 = 600.0;
/// How far above the horizon the viewer looks from, in radians.
pub const ELEVATION: f32 = 0.34;
/// Jar radius, and the height of its soil line and rim, in points.
pub const RADIUS: f32 = 292.0;
pub const SOIL_LINE: f32 = -92.0;
const SOIL_DEPTH: f32 = 0.27;
const RIM: f32 = 176.0;

pub const SOIL_WIDTH: f32 = 600.0;
pub const SOIL_HEIGHT: f32 = 300.0;
/// Height of the soil picture's middle in the window, in points.
pub const SOIL_MIDDLE: f32 = SOIL_LINE - 30.0;

/// Smooth value noise, 0 to 1, repeatable for a seed.
fn noise(x: f32, y: f32, seed: u64) -> f32 {
    let corner = |i: i32, j: i32| {
        let mix = (i as i64 as u64).wrapping_mul(0x9e37_79b1)
            ^ (j as i64 as u64).wrapping_mul(0x85eb_ca77_c2b2);
        Dice::new(seed ^ mix).roll()
    };
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (u, v) = (
        smoothstep(0.0, 1.0, x - x.floor()),
        smoothstep(0.0, 1.0, y - y.floor()),
    );
    let low = corner(i, j) + (corner(i + 1, j) - corner(i, j)) * u;
    let high = corner(i, j + 1) + (corner(i + 1, j + 1) - corner(i, j + 1)) * u;
    low + (high - low) * v
}

fn soil_height(x: f32, y: f32, seed: u64) -> f32 {
    let gentle = noise(x * 2.1 + 7.0, y * 2.1 + 3.0, seed) - 0.5;
    let crumbs = noise(x * 19.0, y * 19.0, seed ^ 1) - 0.5;
    let grains = noise(x * 47.0, y * 47.0, seed ^ 2) - 0.5;
    let flat = 1.0 - smoothstep(0.82, 1.0, (x * x + y * y).sqrt());
    0.055 * gentle * flat + 0.020 * crumbs + 0.012 * grains
}

/// Pebbles packed side by side: the grey of the nearest one, darker at its rim.
fn pebbles(x: f32, y: f32, seed: u64) -> f32 {
    let (mut nearest, mut second, mut grey) = (9.0f32, 9.0f32, 0.0);
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = (x.floor() as i32 + i, y.floor() as i32 + j);
            let mix = (cx as i64 as u64).wrapping_mul(0x9e37_79b1)
                ^ (cy as i64 as u64).wrapping_mul(0x85eb_ca77_c2b2);
            let mut dice = Dice::new(seed ^ mix);
            let (dx, dy) = (cx as f32 + dice.roll() - x, cy as f32 + dice.roll() - y);
            let far = (dx * dx + dy * dy).sqrt();
            if far < nearest {
                (second, nearest) = (nearest, far);
                grey = dice.between(0.55, 1.15);
            } else {
                second = second.min(far);
            }
        }
    }
    grey * (0.25 + 0.75 * smoothstep(0.02, 0.28, second - nearest))
}

/// Soil seen through the jar: a crumbly top and three layers down the side.
pub fn soil(seed: u64, pixels_per_point: f32) -> Picture {
    let mut mesh = Mesh::default();
    let dark = hex(0x3b2a1f);
    let light = hex(0x6b4e37);
    mesh.add_grid(361, 120, |u, v| {
        let (turn, far) = (u * 2.0 * PI, v.sqrt() * 0.985);
        let (x, y) = (turn.cos() * far, turn.sin() * far);
        let z = soil_height(x, y, seed);
        let patch = noise(x * 6.0, y * 6.0, seed ^ 3);
        let grain = noise(x * 60.0, y * 60.0, seed ^ 4);
        let color = dark.lerp(light, 0.65 * patch * grain + 0.25 * grain);
        (
            Vec3::new(x, y, z),
            color,
            0.55 + 14.0 * z.clamp(-0.03, 0.03),
        )
    });

    // Down the glass: dark soil, a thin charcoal line, sand, then gravel.
    let charcoal = hex(0x1f1c1a);
    let sand = hex(0xb08f62);
    let gravel = hex(0x8b857a);
    mesh.add_grid(1201, 110, |u, v| {
        let turn = -PI * (u * 1.04 - 0.02);
        let (x, y) = (turn.cos() * 0.985, turn.sin() * 0.985);
        let wobble = (noise(u * 14.0, 0.5, seed ^ 5) - 0.5) * 0.09
            + (noise(u * 60.0, 1.5, seed ^ 6) - 0.5) * 0.03;
        let depth = v + wobble;
        let grain = noise(u * 330.0, v * 34.0, seed ^ 7);
        let earth = dark.lerp(light, 0.55 * grain);
        let color = if depth < 0.52 {
            earth
        } else if depth < 0.58 {
            earth.lerp(charcoal, 0.85)
        } else if depth < 0.74 {
            sand * (0.72 + 0.36 * grain)
        } else {
            gravel * pebbles(u * 92.0, v * 9.5, seed ^ 8)
        };
        let top = soil_height(x, y, seed);
        // The side reaches a little above the rim of the top, which has fewer points.
        let z = if v == 0.0 {
            top + 0.02
        } else {
            top - (SOIL_DEPTH + top) * v
        };
        // Glass curves away from the light at both sides.
        let turned = (-turn.sin()).max(0.0);
        (Vec3::new(x, y, z), color, 0.35 + 0.55 * turned)
    });

    let mut dice = Dice::new(seed ^ 9);
    for _ in 0..34 {
        let (turn, far) = (dice.between(0.0, 2.0 * PI), dice.roll().sqrt() * 0.9);
        let (x, y) = (turn.cos() * far, turn.sin() * far);
        let foot = Vec3::new(x, y, soil_height(x, y, seed));
        let size = 0.010 + 0.034 * dice.roll().powi(3);
        let squash = dice.between(0.55, 0.85);
        let grey = hex(0x9a9184) * dice.between(0.55, 1.1);
        mesh.add_grid(13, 7, |u, v| {
            let (a, b) = (u * 2.0 * PI, v * PI * 0.55);
            let lump = 1.0 + 0.10 * (a * 3.0 + x * 40.0).sin();
            let shape = Vec3::new(
                b.sin() * a.cos() * lump,
                b.sin() * a.sin(),
                b.cos() * squash,
            );
            (foot + shape * size, grey, 0.5 + 0.5 * b.cos().max(0.0))
        });
    }

    let view = View {
        width: (SOIL_WIDTH * pixels_per_point) as usize,
        height: (SOIL_HEIGHT * pixels_per_point) as usize,
        elevation: ELEVATION,
        scale: RADIUS * pixels_per_point,
        origin: (0.5, 0.5 - (SOIL_LINE - SOIL_MIDDLE) / SOIL_HEIGHT),
        ground_shadow: 0.0,
    };
    render(&mesh, &view, 0.0)
}

/// Fills a window-sized picture. `paint` gets points measured from the middle,
/// y up, and returns a linear color and its cover.
fn paint(pixels_per_point: f32, paint: impl Fn(f32, f32) -> (Vec3, f32)) -> Picture {
    let width = (WIDTH * pixels_per_point) as usize;
    let height = (HEIGHT * pixels_per_point) as usize;
    let mut rgba = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        for column in 0..width {
            let x = (column as f32 + 0.5) / pixels_per_point - WIDTH / 2.0;
            let y = HEIGHT / 2.0 - (row as f32 + 0.5) / pixels_per_point;
            let (color, cover) = paint(x, y);
            // One level of dither keeps the long gradients from banding.
            let spot = (column as u64) << 32 | row as u64;
            let dither = Dice::new(spot).roll();
            for channel in [color.x, color.y, color.z] {
                rgba.push((to_srgb(channel) * 255.0 + dither) as u8);
            }
            rgba.push((cover.clamp(0.0, 1.0) * 255.0 + dither) as u8);
        }
    }
    Picture {
        width,
        height,
        rgba,
    }
}

/// A plain wall with window light on it, and the table the jar stands on.
pub fn backdrop(pixels_per_point: f32) -> Picture {
    let wall = hex(0xa9b3ab);
    let table = hex(0x8a6f57);
    let table_line = -168.0;
    paint(pixels_per_point, |x, y| {
        let glow = (-((x + 190.0).powi(2) / 1.5e5 + (y - 150.0).powi(2) / 7.0e4)).exp();
        let edge = 1.0 - 0.35 * ((x / 400.0).powi(2) + (y / 300.0).powi(2)) * 0.6;
        let behind = wall * (0.55 + 0.62 * glow) * edge;
        let near = smoothstep(table_line, -300.0, y);
        // The jar's own soft shadow, falling away from the window.
        let shade = (-(((x - 46.0) / 330.0).powi(2) + ((y + 262.0) / 46.0).powi(2))).exp();
        let top = table * (0.42 + 0.34 * near + 0.18 * glow) * edge * (1.0 - 0.62 * shade);
        let blend = smoothstep(table_line + 5.0, table_line - 5.0, y);
        (behind.lerp(top, blend), 1.0)
    })
}

/// At `x`: how far across the jar, 0 in the middle and 1 at the edge, then its lower and upper outline.
fn jar_shape(x: f32) -> (f32, f32, f32) {
    let flat = ELEVATION.sin();
    let bottom = SOIL_LINE - SOIL_DEPTH * RADIUS * ELEVATION.cos();
    let across = x / (RADIUS * 1.012);
    let bow = (1.0 - across * across).max(0.0).sqrt() * RADIUS * flat;
    (across, bottom - bow, RIM + bow)
}

/// The far wall and rim, behind the plants.
pub fn glass_back(pixels_per_point: f32) -> Picture {
    let tint = hex(0xcfe3da);
    paint(pixels_per_point, |x, y| {
        let (across, low, high) = jar_shape(x);
        if across.abs() >= 1.0 || y < low || y > high {
            return (tint, 0.0);
        }
        let side = across.abs().powi(6);
        let rim = (-((y - high) / 2.2).powi(2)).exp();
        (tint, 0.07 + 0.10 * side + 0.42 * rim)
    })
}

/// Edges, the near rim and two window reflections, in front of everything.
pub fn glass_front(pixels_per_point: f32) -> Picture {
    let light = hex(0xf4fbf7);
    paint(pixels_per_point, |x, y| {
        let (across, low, high) = jar_shape(x);
        let near_rim = 2.0 * RIM - high;
        let mut cover = 0.0f32;
        if across.abs() < 1.0 && y >= low {
            cover += 0.55 * (-((y - near_rim) / 1.8).powi(2)).exp();
            cover += 0.20 * (-((y - near_rim + 7.0) / 3.5).powi(2)).exp();
            cover += 0.35 * (-((y - low) / 3.0).powi(2)).exp();
            if y < near_rim {
                let wall = (y - low) / (near_rim - low);
                cover += 0.50 * across.abs().powi(26) + 0.10 * across.abs().powi(5);
                let fade = smoothstep(0.02, 0.22, wall) * smoothstep(0.99, 0.80, wall);
                let streak =
                    |center: f32, half: f32| smoothstep(half, half * 0.45, (across - center).abs());
                cover += 0.20 * streak(-0.80, 0.055) * fade;
                cover += 0.10 * streak(-0.68, 0.022) * fade;
                cover += 0.10 * streak(0.86, 0.030) * fade;
            }
        }
        (light, cover)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alphas(picture: &Picture) -> impl Iterator<Item = u8> + '_ {
        picture.rgba.chunks(4).map(|pixel| pixel[3])
    }

    fn alpha_in_the_middle(picture: &Picture) -> u8 {
        picture.rgba[(picture.height / 2 * picture.width + picture.width / 2) * 4 + 3]
    }

    #[test]
    fn the_wall_leaves_no_hole() {
        assert!(alphas(&backdrop(0.25)).all(|alpha| alpha == 255));
    }

    #[test]
    fn the_glass_can_be_seen_through_and_ends_at_the_jar() {
        for glass in [glass_back(0.25), glass_front(0.25)] {
            assert!(alpha_in_the_middle(&glass) < 90);
            assert_eq!(glass.rgba[3], 0, "the corner is outside the jar");
            assert!(alphas(&glass).any(|alpha| alpha > 60), "no rim to be seen");
        }
    }

    #[test]
    fn the_soil_has_no_hole_between_its_edges() {
        for seed in 0..3 {
            let soil = soil(seed, 1.0);
            for x in 0..soil.width {
                let column = (0..soil.height).map(|y| soil.rgba[(y * soil.width + x) * 4 + 3]);
                let solid: Vec<_> = column
                    .enumerate()
                    .filter(|(_, a)| *a == 255)
                    .map(|(y, _)| y)
                    .collect();
                if let (Some(first), Some(last)) = (solid.first(), solid.last()) {
                    assert_eq!(last - first + 1, solid.len(), "seed {seed}, column {x}");
                }
            }
        }
    }

    #[test]
    fn a_seed_always_lays_the_same_soil() {
        let soil_of = |seed| soil(seed, 0.25).rgba;
        assert_eq!(soil_of(5), soil_of(5));
        assert_ne!(soil_of(5), soil_of(6));
    }
}
