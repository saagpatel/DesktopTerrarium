use crate::components::{Plant, PlantDrawing, PlantSpecies};
use crate::resources::BehaviorSignals;
use crate::systems::garden::{age_after, draw_plant, framing, PIXELS_PER_POINT};
use crate::systems::setup::{foot_anchor, to_image};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::tasks::{block_on, poll_once, AsyncComputeTaskPool};

/// Redraw once a plant is this much older: about every ten active minutes.
const VISIBLE_GROWTH: f32 = 0.002;

pub fn plant_growth_system(mut plants: Query<&mut Plant>, behavior: Res<BehaviorSignals>) {
    let age = age_after(behavior.total_active_secs);
    for mut plant in &mut plants {
        if plant.age != age {
            plant.age = age;
        }
    }
}

fn needs_drawing(plant: &Plant) -> bool {
    match plant.drawn {
        None => true,
        Some((species, seed, age)) => {
            species != plant.species
                || seed != plant.seed
                || (plant.age - age).abs() >= VISIBLE_GROWTH
                || (plant.age == 1.0 && age != 1.0)
        }
    }
}

pub fn start_plant_drawings(
    mut commands: Commands,
    plants: Query<(Entity, &Plant), Without<PlantDrawing>>,
) {
    for (entity, plant) in &plants {
        if needs_drawing(plant) {
            let (species, seed, age) = (plant.species, plant.seed, plant.age);
            let task = AsyncComputeTaskPool::get().spawn(async move {
                let picture = draw_plant(species, seed, age, PIXELS_PER_POINT);
                (species, seed, age, picture)
            });
            commands.entity(entity).insert(PlantDrawing(task));
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn finish_plant_drawings(
    mut commands: Commands,
    mut plants: Query<(
        Entity,
        &mut Plant,
        &mut PlantDrawing,
        &mut Sprite,
        &mut Anchor,
        &mut Visibility,
    )>,
    mut images: ResMut<Assets<Image>>,
) {
    for (entity, mut plant, mut drawing, mut sprite, mut anchor, mut visibility) in &mut plants {
        if let Some((species, seed, age, picture)) = block_on(poll_once(&mut drawing.0)) {
            sprite.image = images.add(to_image(picture));
            sprite.custom_size = Some(framing(species).size);
            *anchor = foot_anchor(species);
            *visibility = Visibility::Inherited;
            plant.drawn = Some((species, seed, age));
            commands.entity(entity).remove::<PlantDrawing>();
        }
    }
}

/// Ferns lean very slightly in the air. The finished picture is turned, not
/// redrawn, and only while the window is in front and frames are smooth.
pub fn sway_ferns(
    windows: Query<&Window>,
    time: Res<Time>,
    mut plants: Query<(&Plant, &mut Transform)>,
) {
    if !windows.single().is_ok_and(|window| window.focused) {
        return;
    }
    let t = time.elapsed_secs();
    for (plant, mut transform) in &mut plants {
        if plant.species == PlantSpecies::Fern {
            let lean = (t * 0.7).sin() * 0.6 + (t * 1.13).sin() * 0.4;
            transform.rotation = Quat::from_rotation_z(lean * 0.010 * plant.age.sqrt());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plant(age: f32, drawn: Option<(PlantSpecies, u64, f32)>) -> Plant {
        Plant {
            species: PlantSpecies::Moss,
            seed: 4,
            age,
            slot: 1,
            drawn,
        }
    }

    #[test]
    fn plants_are_redrawn_only_when_the_change_would_show() {
        let same = Some((PlantSpecies::Moss, 4, 0.5));
        assert!(needs_drawing(&plant(0.5, None)));
        assert!(!needs_drawing(&plant(0.5, same)));
        assert!(!needs_drawing(&plant(0.5019, same)));
        assert!(needs_drawing(&plant(0.5021, same)));
        assert!(needs_drawing(&plant(
            0.5,
            Some((PlantSpecies::Moss, 5, 0.5))
        )));
        assert!(needs_drawing(&plant(
            1.0,
            Some((PlantSpecies::Moss, 4, 0.9995))
        )));
        assert!(!needs_drawing(&plant(
            1.0,
            Some((PlantSpecies::Moss, 4, 1.0))
        )));
    }
}
