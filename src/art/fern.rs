//! A crown of fronds. Each one starts as a tight spiral and unrolls from the
//! foot; its leaflets open only behind the part that is still rolled up.

use super::math::Vec3;
use super::raster::{hex, Mesh};
use super::{ease, smoothstep, Dice};
use std::f32::consts::PI;

const FRONDS: u32 = 11;
const STEPS: usize = 72;
const PAIRS: usize = 29;

pub fn fern(age: f32, seed: u64) -> Mesh {
    let mut mesh = Mesh::default();
    let mut dice = Dice::new(seed);
    let spin = dice.between(0.0, 2.0 * PI);
    let spread = dice.between(0.85, 1.2);
    let tint = dice.between(-1.0, 1.0);
    for i in 0..FRONDS {
        let frond = Frond {
            // The first two are up on day one; the rest follow, unevenly.
            born: (i as f32 - 1.6) / FRONDS as f32 * 0.86 + dice.between(-0.02, 0.02),
            turn: spin + i as f32 * 2.4 + dice.between(-0.4, 0.4),
            length: dice.between(0.95, 1.28) * (0.72 + 0.28 * (i as f32 / 5.0).min(1.0)),
            lean: dice.between(0.10, 0.50) * spread,
            arch: dice.between(1.0, 1.75) * spread,
            sway: dice.between(-0.35, 0.35),
            tint: tint * 0.6 + dice.between(-0.5, 0.5),
        };
        let grown = ((age - frond.born) / 0.42).clamp(0.0, 1.0);
        if grown > 0.0 {
            frond.add_to(&mut mesh, grown);
        }
    }
    mesh
}

struct Frond {
    born: f32,
    turn: f32,
    length: f32,
    lean: f32,
    arch: f32,
    sway: f32,
    tint: f32,
}

struct Joint {
    at: Vec3,
    along: Vec3,
    up: Vec3,
    side: Vec3,
}

impl Frond {
    fn add_to(&self, mesh: &mut Mesh, grown: f32) {
        let length = self.length * (0.16 + 0.84 * ease(grown));
        // How far up the stem the spiral has already let go.
        let unrolled = 0.22 + 0.80 * smoothstep(0.08, 1.0, grown);
        let spine = self.spine(length, unrolled);

        let young = hex(0xa9c46a);
        let grown_green = hex(0x4c8a45);
        let green = young.lerp(grown_green, smoothstep(0.25, 1.0, grown))
            * Vec3::new(1.0 + 0.14 * self.tint, 1.0, 1.0 - 0.08 * self.tint);
        let stem = hex(0x6f6a35).lerp(green, 0.45);

        mesh.add_grid(7, STEPS, |u, s| {
            let joint = &spine[(s * (STEPS - 1) as f32).round() as usize];
            let around = u * 2.0 * PI;
            let thick = 0.013 * (1.0 - 0.86 * s) * (0.55 + 0.45 * grown)
                + 0.010 * (1.0 - smoothstep(0.0, 0.25, grown));
            let offset = joint.side * around.cos() + joint.up * around.sin();
            (
                joint.at + offset * thick,
                stem,
                0.35 + 0.65 * smoothstep(0.0, 0.4, s),
            )
        });

        for pair in 0..PAIRS {
            let s = 0.13 + 0.87 * (pair as f32 + 0.5) / PAIRS as f32;
            let open = smoothstep(unrolled + 0.02, unrolled - 0.30, s);
            let taper = smoothstep(0.02, 0.36, s) * (1.03 - s).max(0.0).powf(0.62) * 1.24;
            let reach = 0.29 * length * taper * (0.16 + 0.84 * open);
            if reach < 0.004 {
                continue;
            }
            let joint = &spine[(s * (STEPS - 1) as f32) as usize];
            for hand in [-1.0f32, 1.0] {
                add_leaflet(mesh, joint, hand, reach, open, green, s);
            }
        }
    }

    fn spine(&self, length: f32, unrolled: f32) -> Vec<Joint> {
        let step = 1.0 / (STEPS - 1) as f32;
        let mut turn = self.turn;
        let mut at = Vec3::new(turn.cos(), turn.sin(), 0.0) * 0.03;
        let mut rolled = 0.0f32;
        let mut spine = Vec::with_capacity(STEPS);
        for i in 0..STEPS {
            let s = i as f32 * step;
            // Past the free part the stem bends ever more tightly, inwards.
            if s > unrolled {
                rolled += step * 7.0 * (4.6 * (s - unrolled) / (1.0 - 0.2)).exp();
            }
            let angle = PI / 2.0 - self.lean - self.arch * s.powf(1.6) * unrolled + rolled;
            turn += self.sway * step;
            let away = Vec3::new(turn.cos(), turn.sin(), 0.0);
            let along = away * angle.cos() + Vec3::Z * angle.sin();
            let up = Vec3::Z * angle.cos() - away * angle.sin();
            spine.push(Joint {
                at,
                along,
                up,
                side: Vec3::new(-turn.sin(), turn.cos(), 0.0),
            });
            // Rolled parts are also drawn in, so the coil stays small.
            let shrink = 1.0 / (1.0 + rolled * 0.16);
            at += along * (length * step * shrink);
        }
        spine
    }
}

fn add_leaflet(
    mesh: &mut Mesh,
    joint: &Joint,
    hand: f32,
    reach: f32,
    open: f32,
    green: Vec3,
    s: f32,
) {
    let sweep = (0.30 + 0.55 * s + 0.6 * (1.0 - open)).min(1.35);
    let out = joint.side * (hand * sweep.cos()) + joint.along * sweep.sin();
    let across = (joint.along * sweep.cos() - joint.side * (hand * sweep.sin())).normalize();
    let half = reach * 0.115 + 0.004;
    let droop = 0.30 * reach;
    mesh.add_grid(5, 19, |u, v| {
        let w = u * 2.0 - 1.0;
        // Small lobes along the edge, fading out at the tip.
        let lobe = 0.70 + 0.30 * (v * 9.0 * PI).sin().abs();
        let shape = (1.0 - v).max(0.0).powf(0.55) * smoothstep(-0.12, 0.10, v) * lobe;
        let fold = 0.35 * half * shape * w.abs();
        let position = joint.at
            + out * (reach * v)
            + across * (w * half * shape + half * 0.5 * v)
            + joint.up * (fold - droop * v * v);
        let vein = 1.0 - 0.18 * (1.0 - w.abs()).powi(3);
        let color = green * vein * (0.86 + 0.24 * v);
        (position, color, 0.45 + 0.55 * smoothstep(0.0, 0.6, v))
    });
}
