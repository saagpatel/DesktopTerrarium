use crate::components::Critter;
use crate::events::CritterDeparted;
use crate::systems::elapsed_secs;
use bevy::prelude::*;

pub fn critter_movement_system(
    mut commands: Commands,
    mut critters: Query<(Entity, &mut Critter, &mut Transform)>,
    time: Res<Time<Real>>,
    mut events: MessageWriter<CritterDeparted>,
) {
    let elapsed = elapsed_secs(&time) as f32;
    for (entity, mut critter, mut transform) in &mut critters {
        // Advance along path
        critter.path_progress += critter.speed * elapsed;

        if critter.path_progress >= 1.0 {
            // Path complete - despawn
            events.write(CritterDeparted {
                species: critter.species,
            });
            commands.entity(entity).despawn();
        } else {
            // Evaluate cubic Bezier curve
            let t = critter.path_progress;
            let pos = cubic_bezier(critter.path, t);
            transform.translation.x = pos.x;
            transform.translation.y = pos.y;
        }
    }
}

fn cubic_bezier(points: [Vec2; 4], t: f32) -> Vec2 {
    let t2 = t * t;
    let t3 = t2 * t;
    let mt = 1.0 - t;
    let mt2 = mt * mt;
    let mt3 = mt2 * mt;

    points[0] * mt3 + points[1] * 3.0 * mt2 * t + points[2] * 3.0 * mt * t2 + points[3] * t3
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::CritterSpecies;
    use bevy::time::{TimePlugin, TimeUpdateStrategy};
    use std::time::Duration;

    /// Seconds a visit takes when a frame comes every `step`.
    fn visit_secs(step: Duration) -> f64 {
        let mut app = App::new();
        app.add_plugins(TimePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(step))
            .add_message::<CritterDeparted>()
            .add_systems(Update, critter_movement_system);
        // The first frame only starts the clock.
        app.update();
        let beetle = app
            .world_mut()
            .spawn((
                Critter {
                    species: CritterSpecies::Beetle,
                    path_progress: 0.0,
                    speed: 0.03,
                    path: [Vec2::ZERO; 4],
                },
                Transform::default(),
            ))
            .id();
        let mut frames = 0;
        while app.world().get_entity(beetle).is_ok() {
            app.update();
            frames += 1;
            assert!(frames < 10_000, "the beetle never leaves");
        }
        f64::from(frames) * step.as_secs_f64()
    }

    #[test]
    fn a_visit_takes_as_long_in_front_of_other_windows_as_behind_them() {
        let front = visit_secs(Duration::from_secs_f64(1.0 / 30.0));
        let behind = visit_secs(Duration::from_millis(500));
        // The whole way at a speed of 0.03 takes 33.3 seconds, give or take a frame.
        assert!((front - 33.3).abs() < 0.6, "in front {front}");
        assert!((behind - 33.3).abs() < 0.6, "behind {behind}");
    }
}
