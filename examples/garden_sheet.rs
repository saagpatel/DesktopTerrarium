//! Draws the garden without opening a window, for judging it by eye:
//!
//!     cargo run --locked --example garden_sheet -- target/garden-sheet
//!
//! Writes a sheet for each plant (two seeds at days 1, 7 and 21), the whole
//! scene at four times of day, and `dial.html`, which turns the angle between
//! succulent leaves so you can watch the spirals fall apart.

use bevy::prelude::*;
use desktop_terrarium::art::raster::{render, Picture, View};
use desktop_terrarium::art::succulent::succulent;
use desktop_terrarium::components::{DayLight, PlantSpecies};
use desktop_terrarium::resources::TimeOfDay;
use desktop_terrarium::systems::{daylight, draw_plant, framing, Still, PLANT_SLOTS};
use std::path::{Path, PathBuf};

const SPECIES: [PlantSpecies; 3] = [
    PlantSpecies::Fern,
    PlantSpecies::Moss,
    PlantSpecies::Succulent,
];

fn blank(width: usize, height: usize) -> Picture {
    let rgba = [70, 74, 72, 255].repeat(width * height);
    Picture {
        width,
        height,
        rgba,
    }
}

/// Lays `top` over `under` with its corner at `left`, `down`, in linear light
/// like the app does.
fn lay(under: &mut Picture, top: &Picture, left: i32, down: i32, light: Color) {
    let light = light.to_linear();
    for y in 0..top.height as i32 {
        for x in 0..top.width as i32 {
            let (tx, ty) = (x + left, y + down);
            if tx < 0 || ty < 0 || tx >= under.width as i32 || ty >= under.height as i32 {
                continue;
            }
            let from = (y as usize * top.width + x as usize) * 4;
            let to = (ty as usize * under.width + tx as usize) * 4;
            let read = |p: &[u8]| Srgba::rgb_u8(p[0], p[1], p[2]);
            let above = LinearRgba::from(read(&top.rgba[from..]));
            let below = LinearRgba::from(read(&under.rgba[to..]));
            let cover = f32::from(top.rgba[from + 3]) / 255.0;
            let mix = |a: f32, b: f32| a * cover + b * (1.0 - cover);
            let mixed = Srgba::from(LinearRgba::rgb(
                mix(above.red * light.red, below.red),
                mix(above.green * light.green, below.green),
                mix(above.blue * light.blue, below.blue),
            ));
            under.rgba[to..to + 3].copy_from_slice(&mixed.to_u8_array()[..3]);
        }
    }
}

fn save(picture: &Picture, path: PathBuf) {
    image::save_buffer(
        &path,
        &picture.rgba,
        picture.width as u32,
        picture.height as u32,
        image::ColorType::Rgba8,
    )
    .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
}

fn garden(age: f32, phase: u8) -> Picture {
    let time_of_day = TimeOfDay { phase, ..default() };
    let mut scene = blank(800, 600);
    let mut put = |picture: &Picture, center: Vec2, place: DayLight| {
        let left = (400.0 + center.x - picture.width as f32 / 2.0) as i32;
        let down = (300.0 - center.y - picture.height as f32 / 2.0) as i32;
        lay(
            &mut scene,
            picture,
            left,
            down,
            daylight(&time_of_day, place),
        );
    };
    for still in [Still::Backdrop, Still::GlassBack, Still::Soil] {
        let place = match still {
            Still::Backdrop => DayLight::Wall,
            _ => DayLight::Garden,
        };
        put(&still.draw(5, 1.0), Vec2::new(0.0, still.place().1), place);
    }
    for slot in [0, 2, 1] {
        let (species, (x, y)) = (SPECIES[slot], PLANT_SLOTS[slot]);
        let frame = framing(species);
        let middle = Vec2::new(x, y + (frame.foot.y - 0.5) * frame.size.y);
        let seed = 40 + slot as u64;
        put(
            &draw_plant(species, seed, age, 1.0),
            middle,
            DayLight::Garden,
        );
    }
    put(
        &Still::GlassFront.draw(5, 1.0),
        Vec2::ZERO,
        DayLight::Garden,
    );
    scene
}

fn write_sheets(folder: &Path) {
    for species in SPECIES {
        let size = framing(species).size;
        let (w, h) = (size.x as usize, size.y as usize);
        let mut sheet = blank(w * 3, h * 2);
        for (row, seed) in [3, 11].into_iter().enumerate() {
            for (column, day) in [1.0, 7.0, 21.0].into_iter().enumerate() {
                let plant = draw_plant(species, seed, day / 21.0, 1.0);
                let corner = ((column * w) as i32, (row * h) as i32);
                lay(&mut sheet, &plant, corner.0, corner.1, Color::WHITE);
            }
        }
        save(
            &sheet,
            folder.join(format!("{species:?}.png").to_lowercase()),
        );
    }
    let mut day = blank(1600, 1200);
    for phase in 0..4u8 {
        let corner = (i32::from(phase % 2) * 800, i32::from(phase / 2) * 600);
        lay(
            &mut day,
            &garden(1.0, phase),
            corner.0,
            corner.1,
            Color::WHITE,
        );
    }
    save(&day, folder.join("day.png"));
}

fn write_dial(folder: &Path) {
    let angles: Vec<f32> = (0..=40).map(|i| 135.5 + 0.1 * i as f32).collect();
    let view = View {
        width: 520,
        height: 520,
        elevation: 1.5,
        scale: 232.0,
        origin: (0.5, 0.5),
        ground_shadow: 0.0,
    };
    for angle in &angles {
        // The golden angle itself, not its rounded name.
        let exact = if (angle - 137.5).abs() < 0.01 {
            137.507_77
        } else {
            *angle
        };
        let mut frame = blank(520, 520);
        lay(
            &mut frame,
            &render(&succulent(1.0, 3, exact), &view, 1.0),
            0,
            0,
            Color::WHITE,
        );
        save(&frame, folder.join(format!("dial-{angle:.1}.png")));
    }
    let names: Vec<String> = angles.iter().map(|angle| format!("{angle:.1}")).collect();
    let page = include_str!("dial.html").replace("ANGLES", &names.join(","));
    std::fs::write(folder.join("dial.html"), page).expect("write dial.html");
}

fn main() {
    let folder = std::env::args()
        .nth(1)
        .unwrap_or("target/garden-sheet".into());
    let folder = PathBuf::from(folder);
    std::fs::create_dir_all(&folder).expect("create the output folder");
    write_sheets(&folder);
    write_dial(&folder);
    println!("Wrote the sheets and dial.html to {}", folder.display());
}
