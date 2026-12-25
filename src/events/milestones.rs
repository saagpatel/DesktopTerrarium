use crate::components::CritterSpecies;
use crate::resources::WeatherType;
use bevy::prelude::*;

#[derive(Message)]
pub struct CritterArrived {
    pub species: CritterSpecies,
}

#[derive(Message)]
pub struct CritterDeparted {
    pub species: CritterSpecies,
}

#[derive(Message)]
pub struct WeatherChanged {
    pub from: WeatherType,
    pub to: WeatherType,
}
