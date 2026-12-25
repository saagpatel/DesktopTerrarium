use bevy::prelude::*;

/// The most one frame may add. Behind other windows a frame comes every half
/// second. After a long stall or a stopped process one could span much more,
/// which nobody spent here.
const LONGEST_STEP_SECS: f64 = 5.0;

/// Seconds that really passed since the last frame, up to the limit above.
///
/// Bevy's default clock drops everything past a quarter of a second per frame,
/// so growth, the day and the weather would run at half speed behind other windows.
pub fn elapsed_secs(time: &Time<Real>) -> f64 {
    time.delta_secs_f64().min(LONGEST_STEP_SECS)
}

#[cfg(test)]
mod tests {
    use crate::components::{Plant, PlantSpecies};
    use crate::events::WeatherChanged;
    use crate::resources::{BehaviorSignals, TimeOfDay, WeatherState};
    use crate::systems::garden::age_after;
    use crate::systems::{
        behavior_tracker_system, plant_growth_system, time_of_day_system,
        weather_transition_system, IdleSource,
    };
    use bevy::prelude::*;
    use bevy::time::{TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;

    /// Runs `steps` frames of `step` each and reports growth, active time, how
    /// far the day has moved and how long the weather has lasted.
    fn run(step: Duration, steps: u32) -> (f32, f64, f32, f32) {
        let mut app = App::new();
        app.add_plugins(TimePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(step))
            .insert_resource(IdleSource(|| Ok(0.0)))
            .init_resource::<BehaviorSignals>()
            .init_resource::<TimeOfDay>()
            .init_resource::<WeatherState>()
            .add_message::<WeatherChanged>()
            .add_systems(
                Update,
                (
                    behavior_tracker_system,
                    plant_growth_system,
                    time_of_day_system,
                    weather_transition_system,
                )
                    .chain(),
            );
        let plant = app
            .world_mut()
            .spawn(Plant {
                species: PlantSpecies::Fern,
                seed: 1,
                age: 0.0,
                slot: 0,
                drawn: None,
            })
            .id();
        // The first frame only starts the clock.
        app.update();
        let start = read(&app, plant);
        for _ in 0..steps {
            app.update();
        }
        let end = read(&app, plant);
        (
            end.0 - start.0,
            end.1 - start.1,
            end.2 - start.2,
            end.3 - start.3,
        )
    }

    fn read(app: &App, plant: Entity) -> (f32, f64, f32, f32) {
        (
            app.world().get::<Plant>(plant).unwrap().age,
            app.world().resource::<BehaviorSignals>().total_active_secs,
            app.world().resource::<TimeOfDay>().progress,
            app.world().resource::<WeatherState>().phase_elapsed,
        )
    }

    #[test]
    fn growth_and_the_day_run_at_one_speed_in_front_and_behind() {
        let front = run(Duration::from_secs_f64(1.0 / 30.0), 1800);
        let behind = run(Duration::from_millis(500), 120);
        assert!((front.1 - 60.0).abs() < 1e-3, "active {}", front.1);
        assert!((behind.1 - 60.0).abs() < 1e-3, "active {}", behind.1);
        // A minute of growth is tiny, so compare it with what a minute should bring.
        let minute = age_after(60.0);
        assert!(minute > 0.0);
        for (growth, _, _, _) in [front, behind] {
            assert!((growth / minute - 1.0).abs() < 1e-3, "{growth} {minute}");
        }
        assert!((front.2 - behind.2).abs() < 1e-4, "{front:?} {behind:?}");
        assert!((front.3 - 60.0).abs() < 1e-2, "weather {}", front.3);
        assert!((behind.3 - 60.0).abs() < 1e-2, "weather {}", behind.3);
    }

    #[test]
    fn a_very_long_frame_adds_five_seconds_everywhere() {
        let long = run(Duration::from_secs(8 * 3600), 1);
        let five = run(Duration::from_secs(1), 5);
        assert!((long.1 - 5.0).abs() < 1e-6, "active {}", long.1);
        assert!(five.0 > 0.0 && five.2 > 0.0);
        assert!((long.0 / five.0 - 1.0).abs() < 1e-3, "{long:?} {five:?}");
        assert!((long.2 - five.2).abs() < 1e-6, "{long:?} {five:?}");
        assert!((long.3 - 5.0).abs() < 1e-6, "weather {}", long.3);
    }
}
