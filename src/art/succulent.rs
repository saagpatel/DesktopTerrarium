//! A rosette. Every leaf turns 137.508 degrees from the one before it and sits
//! at a distance that grows with the square root of its age, which is all it
//! takes for the spirals to come out in Fibonacci numbers.

use super::math::Vec3;
use super::raster::{hex, Mesh};
use super::{ease, smoothstep, Dice};
use std::f32::consts::PI;

/// 360 degrees divided by the golden ratio squared.
pub const GOLDEN_ANGLE_DEGREES: f32 = 137.507_77;
const FULL_LEAVES: f32 = 96.0;

/// Leaves present at `age` (0 to 1). Fractions are a leaf still unfolding.
pub fn leaf_count(age: f32) -> f32 {
    5.0 + (FULL_LEAVES - 5.0) * ease(age)
}

/// Where leaf `birth` sits in the flat, before any tilt: turn and distance.
pub fn leaf_place(birth: u32, count: f32, divergence_degrees: f32) -> (f32, f32) {
    let turn = (birth as f32 * divergence_degrees).to_radians();
    (turn, (count - birth as f32).max(0.0).sqrt())
}

pub fn succulent(age: f32, seed: u64, divergence_degrees: f32) -> Mesh {
    let count = leaf_count(age);
    let reach = 1.0 / FULL_LEAVES.sqrt();
    let mut mesh = Mesh::default();
    let mut dice = Dice::new(seed);
    let tint = dice.between(-1.0, 1.0);
    let spin = dice.between(0.0, 2.0 * PI);
    // Leaves are drawn from the plant's first one, so a leaf keeps its own
    // small quirks for its whole life while newer ones push it outwards.
    for birth in 0..count.ceil() as u32 {
        let quirk = [
            dice.between(-1.0, 1.0),
            dice.between(-1.0, 1.0),
            dice.between(-1.0, 1.0),
        ];
        let (turn, distance) = leaf_place(birth, count, divergence_degrees);
        let out = distance * reach;
        if out <= 0.0 {
            continue;
        }
        add_leaf(&mut mesh, turn + spin, out, quirk, tint);
    }
    mesh
}

fn add_leaf(mesh: &mut Mesh, turn: f32, out: f32, quirk: [f32; 3], tint: f32) {
    let turn = turn + quirk[0] * 0.045;
    let away = Vec3::new(turn.cos(), turn.sin(), 0.0);
    let side = Vec3::new(-turn.sin(), turn.cos(), 0.0);

    let open = smoothstep(0.0, 1.0, out);
    let length = (0.10 + 0.90 * out) * (1.0 + 0.05 * quirk[1]);
    let width = length * (0.33 - 0.07 * open);
    let lift = (82.0 - 74.0 * open.powf(0.8) + 5.0 * quirk[2]).to_radians();
    let curl = (26.0 + 22.0 * open).to_radians();
    let base = away * (0.05 * out) + Vec3::Z * (0.16 * (1.0 - out));

    // The middle line bends upwards towards the tip.
    const STEPS: usize = 26;
    let mut spine = [(base, away, Vec3::Z); STEPS];
    let mut at = base;
    for (i, slot) in spine.iter_mut().enumerate() {
        let s = i as f32 / (STEPS - 1) as f32;
        let angle = lift - curl * 0.35 + curl * s * s;
        let along = away * angle.cos() + Vec3::Z * angle.sin();
        let up = Vec3::Z * angle.cos() - away * angle.sin();
        *slot = (at, along, up);
        at += along * (length / (STEPS - 1) as f32);
    }

    let inner = hex(0x9cc3a0);
    let outer = hex(0x6d9f8d);
    let blush = hex(0xc9707a);
    let body = inner.lerp(outer, open) * (1.0 + 0.07 * quirk[1]);
    let body = body * Vec3::new(1.0 + 0.10 * tint, 1.0, 1.0 - 0.10 * tint);

    for face in [1.0f32, -1.0] {
        mesh.add_grid(13, STEPS, |u, s| {
            let row = (s * (STEPS - 1) as f32).round() as usize;
            let (center, _, up) = spine[row];
            let across = u * 2.0 - 1.0;
            let half = width * outline(s);
            let edge = 1.0 - across * across;
            // Hollow above, rounded below, meeting in a thin rim.
            let depth = if face > 0.0 {
                -0.22 * half * edge
            } else {
                -(0.22 * half + 0.055 * length * (1.0 - 0.6 * s)) * edge
            };
            let position = center + side * (across * half) + up * (depth + 0.18 * half);
            let rim = smoothstep(0.72, 1.0, across.abs()) * smoothstep(0.35, 0.9, s);
            let tip = smoothstep(0.86, 1.0, s);
            let warmth = (0.55 * rim + 0.85 * tip).min(0.9) * (0.75 + 0.25 * quirk[2]);
            let pale = 1.0 + 0.16 * smoothstep(0.1, 0.8, s) * edge;
            let color = (body * pale).lerp(blush, warmth * (0.45 + 0.4 * open));
            let color = if face > 0.0 { color } else { color * 0.86 };
            let openness = 0.22 + 0.78 * smoothstep(0.05, 0.75, s);
            (position, color, openness)
        });
    }
}

/// Half-width along the leaf: narrow foot, full shoulder, short point.
fn outline(s: f32) -> f32 {
    let foot = 0.42 + 0.58 * smoothstep(0.0, 0.66, s);
    let u = ((s - 0.62) / 0.38).max(0.0);
    let point = (1.0 - u.powf(2.3)).max(0.0).powf(0.62);
    foot * point
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many leaves apart the closest neighbours of each outer leaf are.
    /// Counting these is counting the plant's spirals.
    fn neighbour_steps(divergence_degrees: f32) -> Vec<u32> {
        let count = leaf_count(1.0);
        let places: Vec<(f32, f32)> = (0..count as u32)
            .map(|birth| {
                let (turn, distance) = leaf_place(birth, count, divergence_degrees);
                (turn.cos() * distance, turn.sin() * distance)
            })
            .collect();
        let mut steps = Vec::new();
        for leaf in 0..30usize {
            let mut others: Vec<(f32, u32)> = (leaf + 1..places.len())
                .map(|other| {
                    let (dx, dy) = (
                        places[leaf].0 - places[other].0,
                        places[leaf].1 - places[other].1,
                    );
                    (dx.hypot(dy), (other - leaf) as u32)
                })
                .collect();
            others.sort_by(|a, b| a.0.total_cmp(&b.0));
            steps.extend(others[..2].iter().map(|other| other.1));
        }
        steps.sort_unstable();
        steps.dedup();
        steps
    }

    #[test]
    fn a_grown_rosette_has_fibonacci_spirals() {
        assert!(leaf_count(1.0) >= 60.0);
        let steps = neighbour_steps(GOLDEN_ANGLE_DEGREES);
        assert!(
            steps.contains(&13) && steps.contains(&21),
            "spirals {steps:?}"
        );
        assert!(
            steps.iter().all(|step| [8, 13, 21, 34].contains(step)),
            "spirals {steps:?}"
        );
    }

    #[test]
    fn one_degree_more_splits_it_into_thirteen_arms() {
        let steps = neighbour_steps(138.5);
        assert_eq!(steps[0], 13, "steps {steps:?}");
        // Every 13th leaf points almost the same way, so arms line up.
        let (count, turn) = (leaf_count(1.0), 13.0f32 * 138.5 % 360.0);
        assert!(turn < 1.0, "13 leaves turn {turn} degrees; {count} leaves");
        let golden = 13.0f32 * GOLDEN_ANGLE_DEGREES % 360.0;
        assert!(golden > 180.0 && 360.0 - golden > 10.0, "golden {golden}");
    }

    #[test]
    fn the_leaves_of_the_grown_plant_point_all_around() {
        let mesh = succulent(1.0, 4, GOLDEN_ANGLE_DEGREES);
        let reach = |v: &crate::art::raster::Vertex| v.position.truncate().length();
        let widest = mesh.vertices.iter().map(reach).fold(0.0, f32::max);
        let mut seen = [false; 12];
        for vertex in mesh.vertices.iter().filter(|v| reach(v) > widest * 0.7) {
            let turn = vertex.position.y.atan2(vertex.position.x) / std::f32::consts::TAU + 0.5;
            seen[(turn * 12.0) as usize % 12] = true;
        }
        assert_eq!(seen, [true; 12]);
    }
}
