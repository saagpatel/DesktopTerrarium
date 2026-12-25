use crate::events::milestones::*;
use crate::resources::*;
use crate::systems;
use bevy::prelude::*;

pub struct TerrariumPlugin;

impl Plugin for TerrariumPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TimeOfDay>()
            .init_resource::<WeatherState>()
            .init_resource::<BehaviorSignals>()
            .init_resource::<systems::IdleSource>()
            .add_message::<CritterArrived>()
            .add_message::<CritterDeparted>()
            .add_message::<WeatherChanged>()
            .add_systems(
                Startup,
                (
                    systems::setup::setup_scene,
                    systems::persistence::setup_persistence,
                    systems::rain::setup_rain_assets,
                    systems::fog::setup_fog_assets,
                    systems::wind::setup_wind_assets,
                    systems::adaptive_framerate::setup_framerate_limits,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    (
                        systems::behavior_tracker::behavior_tracker_system,
                        systems::plant_growth::plant_growth_system,
                        systems::plant_growth::start_plant_drawings,
                        systems::plant_growth::finish_plant_drawings,
                        systems::critter_spawner::critter_spawner_system,
                    )
                        .chain(),
                    systems::setup::finish_still_drawings,
                    systems::parallax::parallax_system,
                    systems::time_of_day::time_of_day_system,
                    systems::plant_growth::sway_ferns,
                    systems::weather_transition::weather_transition_system,
                    systems::rain::rain_spawn_system,
                    systems::rain::rain_update_system,
                    systems::fog::fog_spawn_system,
                    systems::fog::fog_update_system,
                    systems::wind::wind_spawn_system,
                    systems::wind::wind_update_system,
                    systems::critter_movement::critter_movement_system,
                    (
                        systems::persistence::save_state_system,
                        systems::persistence::say_when_not_saving,
                    )
                        .chain(),
                ),
            );
        systems::persistence::save_on_exit(app);
    }
}
