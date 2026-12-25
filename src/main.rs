use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResizeConstraints, WindowResolution};
use desktop_terrarium::plugins;
use desktop_terrarium::systems::GrowthPreview;

/// `--days N` shows the garden N days on, without touching the saved one.
fn preview_days(mut args: impl Iterator<Item = String>) -> Result<Option<f64>, String> {
    let days = loop {
        match args.next() {
            None => return Ok(None),
            Some(arg) if arg == "--days" => break args.next(),
            Some(arg) => {
                if let Some(days) = arg.strip_prefix("--days=") {
                    break Some(days.to_string());
                }
            }
        }
    };
    match days.map(|days| days.parse::<f64>()) {
        Some(Ok(days)) if days.is_finite() => Ok(Some(days)),
        _ => Err("--days needs a number, for example --days 7".to_string()),
    }
}

fn main() {
    let days = preview_days(std::env::args()).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2);
    });
    let mut app = App::new();
    if let Some(days) = days {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preview_is_never_taken_for_the_real_garden() {
        let days = |args: &[&str]| preview_days(args.iter().map(|arg| arg.to_string()));
        assert_eq!(days(&["app"]), Ok(None));
        assert_eq!(days(&["app", "--days", "7"]), Ok(Some(7.0)));
        assert_eq!(days(&["app", "--days=7.5"]), Ok(Some(7.5)));
        for wrong in [
            &["app", "--days"][..],
            &["app", "--days="],
            &["app", "--days", "x"],
            &["app", "--days=nan"],
        ] {
            assert!(days(wrong).is_err(), "{wrong:?}");
        }
    }
}
