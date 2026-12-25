use bevy::prelude::*;
use bevy::tasks::Task;
use serde::{Deserialize, Serialize};

use crate::art::raster::Picture;

#[derive(Component)]
pub struct Plant {
    pub species: PlantSpecies,
    /// Decides every leaf. Chosen once, then saved with the garden.
    pub seed: u64,
    /// 0 when it breaks the soil, 1 when fully grown.
    pub age: f32,
    /// Position index in the terrarium (0, 1, 2 for the 3 plant slots).
    pub slot: u8,
    /// Species, seed and age of the picture on screen, if there is one yet.
    pub drawn: Option<(PlantSpecies, u64, f32)>,
}

/// A new picture of the plant, being drawn away from the frame loop.
#[derive(Component)]
pub struct PlantDrawing(pub Task<(PlantSpecies, u64, f32, Picture)>);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Debug)]
pub enum PlantSpecies {
    Fern,
    Moss,
    Succulent,
}
