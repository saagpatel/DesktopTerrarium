use crate::components::{Critter, CritterSpecies};
use crate::events::CritterArrived;
use crate::resources::{ActivityStatus, BehaviorSignals};
use crate::systems::elapsed_secs;
use bevy::prelude::*;
use rand::{Rng, RngExt};

/// Active seconds between two chances for a beetle.
const BEETLE_SECS: f64 = 60.0;

#[derive(Default)]
pub struct SpawnTimers {
    butterfly: f32,
    beetle: f64,
}

impl SpawnTimers {
    /// Counts active time and says when the next chance is due. What is left over counts towards
    /// the one after it, so slow frames do not make the chances rarer.
    fn beetle_is_due(&mut self, active_secs: f64) -> bool {
        self.beetle += active_secs;
        let due = self.beetle >= BEETLE_SECS;
        if due {
            self.beetle -= BEETLE_SECS;
        }
        due
    }
}

pub fn critter_spawner_system(
    mut commands: Commands,
    behavior: Res<BehaviorSignals>,
    existing_critters: Query<&Critter>,
    time: Res<Time<Real>>,
    mut timers: Local<SpawnTimers>,
    asset_server: Res<AssetServer>,
    mut events: MessageWriter<CritterArrived>,
) {
    let elapsed = elapsed_secs(&time);
    timers.butterfly += elapsed as f32;

    // Butterfly: spawns after 30 minutes of focus
    if behavior_allows_butterfly(behavior.current_focus_streak_secs) {
        let has_butterfly = existing_critters
            .iter()
            .any(|c| c.species == CritterSpecies::Butterfly);
        if !has_butterfly && timers.butterfly > 5.0 {
            let mut rng = rand::rng();
            let path = random_butterfly_path(&mut rng);

            commands.spawn((
                Sprite {
                    image: asset_server.load("critters/butterfly.png"),
                    ..default()
                },
                Transform::from_xyz(path[0].x, path[0].y, 40.0),
                Critter {
                    species: CritterSpecies::Butterfly,
                    path_progress: 0.0,
                    speed: 0.05,
                    path,
                },
            ));

            events.write(CritterArrived {
                species: CritterSpecies::Butterfly,
            });
            timers.butterfly = 0.0;
        }
    }

    // Beetle: 5% chance per minute when active
    if behavior.activity == ActivityStatus::Active && timers.beetle_is_due(elapsed) {
        let mut rng = rand::rng();
        if rng.random::<f32>() < 0.05 {
            let has_beetle = existing_critters
                .iter()
                .any(|c| c.species == CritterSpecies::Beetle);
            if !has_beetle {
                let path = random_butterfly_path(&mut rng);

                commands.spawn((
                    Sprite {
                        image: asset_server.load("critters/beetle.png"),
                        ..default()
                    },
                    Transform::from_xyz(path[0].x, path[0].y, 40.0),
                    Critter {
                        species: CritterSpecies::Beetle,
                        path_progress: 0.0,
                        speed: 0.03,
                        path,
                    },
                ));

                events.write(CritterArrived {
                    species: CritterSpecies::Beetle,
                });
            }
        }
    }
}

fn random_butterfly_path(rng: &mut impl Rng) -> [Vec2; 4] {
    let enter_side = if rng.random_bool(0.5) { -1.0 } else { 1.0 };
    [
        Vec2::new(enter_side * 500.0, rng.random_range(-100.0..200.0)),
        Vec2::new(enter_side * 200.0, rng.random_range(0.0..250.0)),
        Vec2::new(-enter_side * 150.0, rng.random_range(-50.0..200.0)),
        Vec2::new(-enter_side * 500.0, rng.random_range(-100.0..200.0)),
    ]
}

fn behavior_allows_butterfly(focus_secs: f64) -> bool {
    focus_secs >= 1800.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beetles_get_as_many_chances_at_any_frame_rate() {
        for frames_per_second in [30u32, 2] {
            let mut timers = SpawnTimers::default();
            let frame = 1.0 / f64::from(frames_per_second);
            // A tenth of a second more than ten minutes, so that rounding cannot cost a chance.
            let frames = 600 * frames_per_second + frames_per_second.div_ceil(10);
            let chances = (0..frames).filter(|_| timers.beetle_is_due(frame)).count();
            assert_eq!(chances, 10, "at {frames_per_second} frames a second");
        }
    }

    #[test]
    fn a_beetle_does_not_delay_the_butterfly() {
        let mut timers = SpawnTimers {
            butterfly: 6.0,
            beetle: 59.0,
        };
        assert!(timers.beetle_is_due(1.0));
        assert!(timers.butterfly > 5.0);
        assert!(behavior_allows_butterfly(1800.0));
    }
}
