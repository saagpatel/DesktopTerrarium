//! Moss: low cushions that spread outwards over the soil from where the first
//! one took hold. In its last week it sends up a few red spore stalks.

use super::math::Vec3;
use super::raster::{hex, Mesh};
use super::{ease, smoothstep, Dice};
use std::f32::consts::PI;

const CUSHIONS: u32 = 26;
/// Shoots per unit of cushion surface.
const SHOOTS: f32 = 5200.0;

pub fn moss(age: f32, seed: u64) -> Mesh {
    let mut mesh = Mesh::default();
    let mut dice = Dice::new(seed);
    // The patch leans one way, so no two gardens share an outline.
    let lean = dice.between(0.0, 2.0 * PI);
    let stretch = dice.between(0.15, 0.45);
    let tint = dice.between(-1.0, 1.0);
    for i in 0..CUSHIONS {
        let share = i as f32 / CUSHIONS as f32;
        let turn = i as f32 * 2.399_963 + dice.between(-0.5, 0.5);
        let far = share.sqrt() * (1.0 + stretch * (turn - lean).cos()) * dice.between(0.8, 1.1);
        let center = Vec3::new(turn.cos(), turn.sin(), 0.0) * (0.82 * far);
        let size = dice.between(0.17, 0.30) * (1.15 - 0.45 * share);
        let shade = dice.between(-0.5, 0.5) + 0.5 * tint;
        // Further cushions start later: the patch creeps, it does not swell.
        let born = share * 0.72 - 0.045;
        let grown = ease(((age - born) / 0.34).clamp(0.0, 1.0));
        let cushion_seed = seed ^ (u64::from(i) + 1).wrapping_mul(0x9e37_79b9);
        if grown > 0.0 {
            add_cushion(&mut mesh, center, size, grown, shade, cushion_seed);
            let ripe = smoothstep(0.70, 1.0, age - 0.10 * share);
            if ripe > 0.0 && i % 2 == 0 {
                // They stand on the cushion as it is now, not as it will be.
                add_spore_stalks(&mut mesh, center, width(size, grown), ripe, cushion_seed);
            }
        }
    }
    mesh
}

/// Half the width of a cushion that will reach `size`.
fn width(size: f32, grown: f32) -> f32 {
    size * (0.25 + 0.75 * grown)
}

fn add_cushion(mesh: &mut Mesh, center: Vec3, size: f32, grown: f32, shade: f32, seed: u64) {
    let radius = width(size, grown);
    let height = radius * (0.50 + 0.16 * grown);
    let deep = hex(0x2f4a22) * (1.0 + 0.1 * shade);
    let tip = hex(0x9cb84a) * Vec3::new(1.0 + 0.16 * shade, 1.0, 1.0);
    let dome = |tilt: f32, turn: f32| {
        center
            + Vec3::new(
                tilt.sin() * turn.cos() * radius,
                tilt.sin() * turn.sin() * radius,
                tilt.cos() * height,
            )
    };
    mesh.add_grid(17, 7, |u, v| {
        (dome(v * PI * 0.5, u * 2.0 * PI) * 0.985, deep * 0.7, 0.2)
    });

    let mut dice = Dice::new(seed);
    let shoots = (SHOOTS * size * size) as u32;
    for i in 0..shoots {
        // Even cover: equal steps down the dome, golden turns around it.
        let down = (i as f32 + 0.5) / shoots as f32;
        let tilt = (1.0 - down * 0.97).acos();
        let turn = i as f32 * 2.399_963 + dice.between(-0.25, 0.25);
        let foot = dome(tilt, turn);
        let out = Vec3::new(
            tilt.sin() * turn.cos(),
            tilt.sin() * turn.sin(),
            tilt.cos() * 1.5,
        )
        .normalize();
        let lean = Vec3::new(
            dice.between(-0.6, 0.6),
            dice.between(-0.6, 0.6),
            dice.between(0.0, 0.5),
        );
        let long = (0.030 + 0.020 * dice.roll()) * (0.5 + 0.5 * grown);
        let bright = dice.between(0.75, 1.15);
        let spin = dice.between(0.0, PI);
        add_shoot(
            mesh,
            foot,
            (out + lean * 0.7).normalize(),
            long,
            spin,
            deep,
            tip * bright,
        );
    }
}

/// Three tiny curved blades around one point: a star seen from above.
fn add_shoot(mesh: &mut Mesh, foot: Vec3, up: Vec3, long: f32, spin: f32, deep: Vec3, tip: Vec3) {
    let side = up.cross(Vec3::new(0.31, 0.77, 0.55)).normalize();
    let other = up.cross(side);
    for blade in 0..3 {
        let turn = spin + blade as f32 * 2.0 * PI / 3.0;
        let away = side * turn.cos() + other * turn.sin();
        let flat = up.cross(away);
        mesh.add_grid(2, 4, |u, v| {
            let w = (u * 2.0 - 1.0) * long * 0.20 * (1.0 - v * v);
            let position = foot + up * (long * v) + away * (long * 0.75 * v * v) + flat * w;
            (position, deep.lerp(tip, 0.25 + 0.75 * v), 0.35 + 0.65 * v)
        });
    }
}

fn add_spore_stalks(mesh: &mut Mesh, center: Vec3, size: f32, ripe: f32, seed: u64) {
    let mut dice = Dice::new(seed ^ 0x5b0e);
    let red = hex(0x9a4a2c);
    let pod = hex(0xb9793a);
    for _ in 0..4 {
        let turn = dice.between(0.0, 2.0 * PI);
        let foot = center
            + Vec3::new(turn.cos(), turn.sin(), 0.0) * (size * dice.between(0.1, 0.55))
            + Vec3::Z * (size * 0.5);
        let lean = Vec3::new(dice.between(-0.2, 0.2), dice.between(-0.2, 0.2), 1.0).normalize();
        let tall = ripe * dice.between(0.14, 0.22);
        let bend = Vec3::new(turn.cos(), turn.sin(), 0.0) * (tall * 0.18);
        let line = |v: f32| foot + lean * (tall * v) + bend * (v * v);
        for (from, to, thick, color) in [(0.0, 1.0, 0.0035, red), (0.97, 1.18, 0.0105, pod)] {
            mesh.add_grid(6, 7, |u, v| {
                let around = u * 2.0 * PI;
                let swell = if thick > 0.005 {
                    (v * PI).sin().max(0.12)
                } else {
                    1.0
                };
                let ring = Vec3::new(around.cos(), around.sin(), 0.0) * (thick * swell);
                (line(from + (to - from) * v) + ring, color, 0.9)
            });
        }
    }
}
