//! Things grown and drawn in code. Nothing in here knows about the app, so the
//! same calls draw the live window, the contact sheets and the tests.

pub mod math {
    pub use bevy::math::Vec3;
}
pub mod fern;
pub mod moss;
pub mod raster;
pub mod scene;
pub mod succulent;

/// Slow start, slow finish.
pub fn ease(x: f32) -> f32 {
    smoothstep(0.0, 1.0, x)
}

pub fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Small repeatable random source (SplitMix64). A saved seed must grow the same
/// plant for ever, so this cannot follow a library's changing generator.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }
    pub fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.roll()
    }
}

#[cfg(test)]
mod tests {
    use super::raster::Mesh;
    use super::*;

    /// Age and seed in, plant out.
    type Grower = fn(f32, u64) -> Mesh;

    fn growers() -> [(&'static str, Grower); 3] {
        [
            ("fern", fern::fern),
            ("moss", moss::moss),
            ("succulent", |age, seed| {
                succulent::succulent(age, seed, succulent::GOLDEN_ANGLE_DEGREES)
            }),
        ]
    }

    fn points(mesh: &Mesh) -> Vec<[u32; 3]> {
        let bits = |v: &raster::Vertex| v.position.to_array().map(f32::to_bits);
        mesh.vertices.iter().map(bits).collect()
    }

    /// These numbers are in people's saved gardens. If this fails, every plant would change.
    #[test]
    fn a_saved_seed_rolls_the_same_numbers_for_ever() {
        let mut dice = Dice::new(9);
        let rolls = [(); 4].map(|_| dice.roll().to_bits());
        assert_eq!(rolls, [0x3f2e_af52, 0x3f40_2d8a, 0x3e87_d856, 0x3f48_e98c,]);
    }

    #[test]
    fn a_seed_always_grows_the_same_plant_and_two_seeds_do_not() {
        for (name, grow) in growers() {
            for age in [0.05, 0.33, 1.0] {
                assert_eq!(points(&grow(age, 9)), points(&grow(age, 9)), "{name}");
                assert_ne!(points(&grow(age, 9)), points(&grow(age, 10)), "{name}");
            }
        }
    }

    #[test]
    fn plants_only_ever_get_bigger() {
        for (name, grow) in growers() {
            let mut last = 0.0f32;
            for step in 0..=20 {
                let mesh = grow(step as f32 / 20.0, 3);
                assert!(!mesh.vertices.is_empty(), "{name} is empty at {step}");
                let reach = mesh
                    .vertices
                    .iter()
                    .map(|v| v.position.length())
                    .fold(0.0, f32::max);
                assert!(reach.is_finite(), "{name}");
                assert!(reach > last * 0.985, "{name} shrank from {last} to {reach}");
                last = reach;
            }
        }
    }
}
