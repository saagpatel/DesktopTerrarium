use crate::events::WeatherChanged;
use crate::resources::WeatherState;
use crate::systems::elapsed_secs;
use bevy::prelude::*;

pub fn weather_transition_system(
    mut weather: ResMut<WeatherState>,
    time: Res<Time<Real>>,
    mut events: MessageWriter<WeatherChanged>,
) {
    let elapsed = elapsed_secs(&time) as f32;

    // Advance time in current phase
    weather.phase_elapsed += elapsed;

    // Check if we're currently transitioning
    if weather.transition_progress < 1.0 {
        // Continue transition
        weather.transition_progress += elapsed / weather.transition_duration_secs;

        if weather.transition_progress >= 1.0 {
            // Transition complete
            weather.current = weather.target;
            weather.transition_progress = 1.0;
        }
    } else {
        // Not transitioning, check if it's time to start a new transition
        if weather.phase_elapsed >= weather.phase_duration_secs {
            // Start transition to next weather
            let new_target = weather.current.next();
            events.write(WeatherChanged {
                from: weather.current,
                to: new_target,
            });

            weather.target = new_target;
            weather.transition_progress = 0.0;
            weather.phase_elapsed = 0.0;
        }
    }
}
