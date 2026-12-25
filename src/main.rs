use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResizeConstraints, WindowResolution};
use desktop_terrarium::plugins;
use desktop_terrarium::systems::GrowthPreview;

/// `--days N` shows the garden N days on, without touching the saved one.
fn preview_days() -> Option<f64> {
    let mut args = std::env::args().skip_while(|arg| arg != "--days");
    args.next()?;
    match args.next().map(|value| value.parse()) {
        Some(Ok(days)) => Some(days),
        _ => {
            eprintln!("--days needs a number, for example --days 7");
            std::process::exit(2);
        }
    }
}

fn main() {
    let mut app = App::new();
    if let Some(days) = preview_days() {
        app.insert_resource(GrowthPreview { days });
    }
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Desktop Terrarium".to_string(),
            resolution: WindowResolution::new(800, 600),
            present_mode: PresentMode::AutoVsync,
            resizable: true,
            resize_constraints: WindowResizeConstraints {
                min_width: 400.0,
                min_height: 300.0,
                ..default()
            },
            ..default()
        }),
        ..default()
    }))
    .add_plugins(plugins::TerrariumPlugin);
    app.run();
}
