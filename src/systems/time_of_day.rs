use crate::components::DayLight;
use crate::resources::TimeOfDay;
use crate::systems::elapsed_secs;
use bevy::prelude::*;

pub fn time_of_day_system(
    mut time_of_day: ResMut<TimeOfDay>,
    time: Res<Time<Real>>,
    mut sprites: Query<(&DayLight, &mut Sprite)>,
) {
    // Advance time
    let phase_duration = time_of_day.cycle_duration_secs / 4.0;
    time_of_day.progress += elapsed_secs(&time) as f32 / phase_duration;

    // Check if we need to advance to next phase
    if time_of_day.progress >= 1.0 {
        time_of_day.phase = (time_of_day.phase + 1) % 4;
        time_of_day.progress = 0.0;
    }

    for (place, mut sprite) in &mut sprites {
        let color = daylight(&time_of_day, *place);
        if sprite.color != color {
            sprite.color = color;
        }
    }
}

/// The color of the light, held through a phase and blended into the next.
pub fn daylight(time_of_day: &TimeOfDay, place: DayLight) -> Color {
    // Morning, day, evening, night; linear light.
    let lights = match place {
        DayLight::Garden => [
            [0.92, 0.82, 0.74],
            [1.00, 1.00, 1.00],
            [0.88, 0.62, 0.44],
            [0.20, 0.27, 0.46],
        ],
        DayLight::Wall => [
            [0.95, 0.80, 0.72],
            [1.00, 1.00, 1.00],
            [0.80, 0.48, 0.33],
            [0.10, 0.14, 0.27],
        ],
    };
    let (phase, next, blend) = time_of_day.crossfade_params();
    let blend = blend * blend * (3.0 - 2.0 * blend);
    let [r, g, b] = std::array::from_fn(|i| {
        let (now, then) = (lights[phase as usize][i], lights[next as usize][i]);
        now + (then - now) * blend
    });
    Color::linear_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_moves_smoothly_through_the_whole_day() {
        for place in [DayLight::Garden, DayLight::Wall] {
            let mut last: Option<LinearRgba> = None;
            for step in 0..=4000 {
                let time_of_day = TimeOfDay {
                    phase: (step / 1000 % 4) as u8,
                    progress: (step % 1000) as f32 / 1000.0,
                    ..default()
                };
                let now = daylight(&time_of_day, place).to_linear();
                if let Some(last) = last {
                    let jump = (now.red - last.red).abs().max((now.blue - last.blue).abs());
                    assert!(jump < 0.01, "{place:?} jumps {jump} at {step}");
                }
                last = Some(now);
            }
        }
    }
}
