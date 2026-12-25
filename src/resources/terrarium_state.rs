use crate::components::PlantSpecies;
use crate::resources::WeatherType;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Resource, Serialize, Deserialize, Clone)]
pub struct TerrariumPersistentState {
    /// Schema version for forward compatibility. Current: 2.
    pub version: u32,
    /// When the terrarium was first created.
    pub created_at: String, // ISO 8601 string, avoids chrono in save format
    /// State of each plant slot.
    pub plants: [PlantSaveData; 3],
    /// Accumulated active seconds (carried across sessions).
    pub total_active_secs: f64,
    /// Longest focus streak ever.
    pub longest_focus_streak_secs: f64,
    /// Current weather type at save time.
    pub weather: WeatherType,
    /// Current time-of-day phase at save time.
    pub time_of_day_phase: u8,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct PlantSaveData {
    pub species: PlantSpecies,
    /// Grows the same plant every time. Its age comes from the active seconds.
    pub seed: u64,
}

impl PlantSaveData {
    pub fn new(species: PlantSpecies) -> Self {
        Self {
            species,
            // 32 bits, so tools that read JSON numbers as floats keep it exact.
            seed: u64::from(rand::random::<u32>()),
        }
    }
}

/// The first save format: four stages, and no seeds.
#[derive(Deserialize)]
pub struct TerrariumStateV1 {
    pub created_at: String,
    pub plants: [PlantV1; 3],
    pub total_active_secs: f64,
    pub longest_focus_streak_secs: f64,
    pub weather: WeatherType,
    pub time_of_day_phase: u8,
}

#[derive(Deserialize)]
pub struct PlantV1 {
    pub species: PlantSpecies,
}

impl From<TerrariumStateV1> for TerrariumPersistentState {
    /// Old stages finished in about an hour, so they are dropped: age now comes
    /// from the active time, which carries over unchanged.
    fn from(old: TerrariumStateV1) -> Self {
        Self {
            version: 2,
            created_at: old.created_at,
            plants: old.plants.map(|plant| PlantSaveData::new(plant.species)),
            total_active_secs: old.total_active_secs,
            longest_focus_streak_secs: old.longest_focus_streak_secs,
            weather: old.weather,
            time_of_day_phase: old.time_of_day_phase,
        }
    }
}

impl Default for TerrariumPersistentState {
    fn default() -> Self {
        Self {
            version: 2,
            created_at: chrono::Utc::now().to_rfc3339(),
            plants: [
                PlantSaveData::new(PlantSpecies::Fern),
                PlantSaveData::new(PlantSpecies::Moss),
                PlantSaveData::new(PlantSpecies::Succulent),
            ],
            total_active_secs: 0.0,
            longest_focus_streak_secs: 0.0,
            weather: WeatherType::Clear,
            time_of_day_phase: 1,
        }
    }
}
