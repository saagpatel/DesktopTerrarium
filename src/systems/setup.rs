use crate::art::raster::Picture;
use crate::components::{DayLight, Plant, PlantSpecies, SceneLayer};
use crate::systems::garden::{framing, Still, PIXELS_PER_POINT, PLANT_SLOTS};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use bevy::tasks::{block_on, poll_once, AsyncComputeTaskPool, Task};

/// The soil never changes, so its seed does not need saving.
const SOIL_SEED: u64 = 5;

/// A still part of the scene, being drawn away from the frame loop.
#[derive(Component)]
pub struct StillDrawing(Task<Picture>);

pub fn to_image(picture: Picture) -> Image {
    Image::new(
        Extent3d {
            width: picture.width as u32,
            height: picture.height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        picture.rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

pub fn setup_scene(mut commands: Commands) {
    commands.spawn(Camera2d);

    let pool = AsyncComputeTaskPool::get();
    for still in Still::ALL {
        let (size, middle) = still.place();
        // Plants stand between the soil and the front of the glass.
        let depth = match still {
            Still::Backdrop => 0.0,
            Still::GlassBack => 10.0,
            Still::Soil => 20.0,
            Still::GlassFront => 60.0,
        };
        let mut layer = commands.spawn((
            still,
            StillDrawing(pool.spawn(async move { still.draw(SOIL_SEED, PIXELS_PER_POINT) })),
            Visibility::Hidden,
            Transform::from_xyz(0.0, middle, depth),
        ));
        if still == Still::Backdrop {
            // Slightly oversized: the wall slides a little behind the jar.
            layer.insert((
                Sprite {
                    custom_size: Some(size * 1.04),
                    ..default()
                },
                SceneLayer { depth_factor: 0.6 },
                DayLight::Wall,
            ));
        } else {
            layer.insert((
                Sprite {
                    custom_size: Some(size),
                    ..default()
                },
                DayLight::Garden,
            ));
        }
    }

    let species = [
        PlantSpecies::Fern,
        PlantSpecies::Moss,
        PlantSpecies::Succulent,
    ];
    for (slot, (species, (x, y))) in species.into_iter().zip(PLANT_SLOTS).enumerate() {
        commands.spawn((
            Sprite::default(),
            Visibility::Hidden,
            foot_anchor(species),
            // Lower on the soil is nearer the viewer.
            Transform::from_xyz(x, y, 30.0 - y / 100.0),
            DayLight::Garden,
            Plant {
                species,
                seed: 0,
                age: 0.0,
                slot: slot as u8,
                drawn: None,
            },
        ));
    }
}

/// Hangs a plant's picture from the point where it meets the soil.
pub fn foot_anchor(species: PlantSpecies) -> Anchor {
    let foot = framing(species).foot;
    Anchor(Vec2::new(foot.x - 0.5, 0.5 - foot.y))
}

pub fn finish_still_drawings(
    mut commands: Commands,
    mut stills: Query<(Entity, &mut StillDrawing, &mut Sprite, &mut Visibility)>,
    mut images: ResMut<Assets<Image>>,
) {
    for (entity, mut drawing, mut sprite, mut visibility) in &mut stills {
        if let Some(picture) = block_on(poll_once(&mut drawing.0)) {
            sprite.image = images.add(to_image(picture));
            *visibility = Visibility::Inherited;
            commands.entity(entity).remove::<StillDrawing>();
        }
    }
}
