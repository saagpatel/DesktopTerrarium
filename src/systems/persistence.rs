use crate::components::Plant;
use crate::errors::TerrariumError;
use crate::resources::{
    BehaviorSignals, TerrariumPersistentState, TerrariumStateV1, TimeOfDay, WeatherState,
};
use crate::systems::garden::active_secs_after;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const STATE_DIR_NAME: &str = "com.desktopterrarium.app";
const STATE_FILE_NAME: &str = "state.json";
const SUPPORTED_STATE_VERSION: u32 = 2;
/// Quitting with Cmd+Q ends the app without another frame, so this is the most it can lose.
const SAVE_EVERY_SECS: f32 = 60.0;
/// Stands behind the window's title while nothing is saved.
const NOT_SAVING: &str = " (not saving, see the log)";
static TEMP_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Resource)]
pub struct PersistenceControl {
    timer: Timer,
    save_allowed: bool,
    last_save_failed: bool,
    /// Another folder than the usual one, for tests.
    dir: Option<PathBuf>,
}

/// Another folder for the garden than the usual one, for tests.
#[derive(Resource)]
pub struct SaveFolder(pub PathBuf);

/// Shows the garden as it would be after this many four-hour days. Reads the
/// real save for its seeds and never writes anything.
#[derive(Resource, Clone, Copy)]
pub struct GrowthPreview {
    pub days: f64,
}

enum LoadOutcome {
    Missing,
    Loaded(TerrariumPersistentState),
    /// Read from the first format, whose file has been backed up.
    Migrated(TerrariumPersistentState),
    /// Read from the first format, but there is no backup, so nothing may be written over it.
    NotBackedUp(TerrariumPersistentState, TerrariumError),
    Rejected(TerrariumError),
}

fn state_dir() -> Result<PathBuf, TerrariumError> {
    if cfg!(test) {
        panic!("a test must not touch the real garden");
    }
    let dir = dirs::data_dir()
        .ok_or_else(|| TerrariumError::StateWriteFailed {
            path: "unknown".into(),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "no data dir"),
        })?
        .join(STATE_DIR_NAME);

    std::fs::create_dir_all(&dir).map_err(|e| TerrariumError::StateWriteFailed {
        path: dir.display().to_string(),
        source: e,
    })?;

    Ok(dir)
}

fn state_path(dir: &Path) -> PathBuf {
    dir.join(STATE_FILE_NAME)
}

pub fn setup_persistence(
    mut commands: Commands,
    mut plants: Query<&mut Plant>,
    mut behavior: ResMut<BehaviorSignals>,
    mut weather: ResMut<WeatherState>,
    mut time_of_day: ResMut<TimeOfDay>,
    preview: Option<Res<GrowthPreview>>,
    folder: Option<Res<SaveFolder>>,
) {
    let dir = folder.map(|folder| folder.0.clone());
    if let Some(preview) = preview {
        let mut state = peek_state(dir.as_deref()).unwrap_or_default();
        state.total_active_secs = active_secs_after(preview.days);
        commands.insert_resource(PersistenceControl {
            timer: Timer::from_seconds(SAVE_EVERY_SECS, TimerMode::Repeating),
            save_allowed: false,
            last_save_failed: false,
            dir: None,
        });
        apply_loaded_state(
            &state,
            &mut plants,
            &mut behavior,
            &mut weather,
            &mut time_of_day,
        );
        commands.insert_resource(state);
        return;
    }

    // New seeds are written at once, so a crash cannot swap the plants.
    let mut last_save_failed = false;
    let mut first_save = |state: TerrariumPersistentState| {
        if let Err(error) = save_to(dir.as_deref(), &state) {
            warn!("Failed to save the new garden: {error}");
            last_save_failed = true;
        }
        (state, true)
    };
    let loaded = match &dir {
        Some(dir) => load_state_from_dir(dir),
        None => load_state(),
    };
    let (state, save_allowed) = match loaded {
        Ok(LoadOutcome::Loaded(state)) => (state, true),
        Ok(LoadOutcome::Migrated(state)) => first_save(state),
        Ok(LoadOutcome::Missing) => first_save(TerrariumPersistentState::default()),
        Ok(LoadOutcome::NotBackedUp(state, error)) => {
            warn!("Could not copy the old garden; it is shown, but nothing is saved: {error}");
            (state, false)
        }
        Ok(LoadOutcome::Rejected(error)) => {
            warn!("Rejected persisted state; preserving it and using defaults: {error}");
            (TerrariumPersistentState::default(), false)
        }
        Err(error) => {
            warn!("Failed to inspect persisted state; saving is disabled: {error}");
            (TerrariumPersistentState::default(), false)
        }
    };

    commands.insert_resource(PersistenceControl {
        timer: Timer::from_seconds(SAVE_EVERY_SECS, TimerMode::Repeating),
        save_allowed,
        last_save_failed,
        dir,
    });

    apply_loaded_state(
        &state,
        &mut plants,
        &mut behavior,
        &mut weather,
        &mut time_of_day,
    );

    commands.insert_resource(state);
}

fn apply_loaded_state(
    state: &TerrariumPersistentState,
    plants: &mut Query<&mut Plant>,
    behavior: &mut BehaviorSignals,
    weather: &mut WeatherState,
    time_of_day: &mut TimeOfDay,
) {
    for mut plant in plants.iter_mut() {
        let slot = plant.slot as usize;
        if slot < state.plants.len() {
            let saved = &state.plants[slot];
            plant.species = saved.species;
            plant.seed = saved.seed;
        }
    }

    behavior.total_active_secs = state.total_active_secs.max(0.0);
    behavior.longest_focus_streak_secs = state.longest_focus_streak_secs.max(0.0);
    behavior.current_focus_streak_secs = 0.0;

    weather.current = state.weather;
    weather.target = state.weather;
    weather.transition_progress = 1.0;
    weather.phase_elapsed = 0.0;

    time_of_day.phase = state.time_of_day_phase % 4;
    time_of_day.progress = 0.0;
}

/// The log is out of sight for most people, so the window says it as well, for as long as it is
/// true. A preview never saves, and whoever starts one asked for that.
pub fn say_when_not_saving(
    control: Res<PersistenceControl>,
    preview: Option<Res<GrowthPreview>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let saving = control.save_allowed && !control.last_save_failed;
    let say = !saving && preview.is_none();
    for mut window in &mut windows {
        // Touched only when it changes, so the title is not set anew with every frame.
        if window.title.ends_with(NOT_SAVING) == say {
            continue;
        }
        if say {
            window.title.push_str(NOT_SAVING);
        } else {
            let plain = window.title.len() - NOT_SAVING.len();
            window.title.truncate(plain);
        }
    }
}

pub fn save_state_system(
    mut control: ResMut<PersistenceControl>,
    mut persistent_state: ResMut<TerrariumPersistentState>,
    plants: Query<&Plant>,
    behavior: Res<BehaviorSignals>,
    weather: Res<WeatherState>,
    time_of_day: Res<TimeOfDay>,
    time: Res<Time<Real>>,
) {
    control.timer.tick(time.delta());

    if control.timer.just_finished() && control.save_allowed {
        update_persistent_state(
            &mut persistent_state,
            &plants,
            &behavior,
            &weather,
            &time_of_day,
        );
        let saved = save_to(control.dir.as_deref(), &persistent_state);
        control.last_save_failed = saved.is_err();
        if let Err(e) = saved {
            warn!("Failed to save state: {}", e);
        }
    }
}

fn save_to(dir: Option<&Path>, state: &TerrariumPersistentState) -> Result<(), TerrariumError> {
    match dir {
        Some(dir) => save_state_to_dir(dir, state),
        None => save_state(state),
    }
}

#[cfg(test)]
fn autosave_state_to_dir(
    dir: &Path,
    state: &TerrariumPersistentState,
    allowed: bool,
) -> Result<(), TerrariumError> {
    if allowed {
        save_state_to_dir(dir, state)
    } else {
        Ok(())
    }
}

/// Saves once more when the app ends. The window says so in `Last`, and the app stops right after
/// that, so a system in `Update` would never hear of it.
pub fn save_on_exit(app: &mut App) {
    app.add_systems(
        Last,
        save_state_on_exit_system
            .after(bevy::window::ExitSystems)
            .in_set(bevy::app::OnAppExitSystems),
    );
}

fn save_state_on_exit_system(
    mut exits: MessageReader<AppExit>,
    control: Res<PersistenceControl>,
    mut persistent_state: ResMut<TerrariumPersistentState>,
    plants: Query<&Plant>,
    behavior: Res<BehaviorSignals>,
    weather: Res<WeatherState>,
    time_of_day: Res<TimeOfDay>,
) {
    if exits.read().next().is_some() && control.save_allowed {
        update_persistent_state(
            &mut persistent_state,
            &plants,
            &behavior,
            &weather,
            &time_of_day,
        );
        if let Err(error) = save_to(control.dir.as_deref(), &persistent_state) {
            warn!("Failed to save state on exit: {error}");
        }
    }
}

fn update_persistent_state(
    persistent_state: &mut TerrariumPersistentState,
    plants: &Query<&Plant>,
    behavior: &BehaviorSignals,
    weather: &WeatherState,
    time_of_day: &TimeOfDay,
) {
    for plant in plants {
        let slot = plant.slot as usize;
        if slot < persistent_state.plants.len() {
            persistent_state.plants[slot].species = plant.species;
            persistent_state.plants[slot].seed = plant.seed;
        }
    }

    persistent_state.version = SUPPORTED_STATE_VERSION;
    if persistent_state.created_at.is_empty() {
        persistent_state.created_at = chrono::Utc::now().to_rfc3339();
    }
    persistent_state.total_active_secs = behavior.total_active_secs.max(0.0);
    persistent_state.longest_focus_streak_secs = behavior.longest_focus_streak_secs.max(0.0);
    persistent_state.weather = weather.current;
    persistent_state.time_of_day_phase = time_of_day.phase % 4;
}

fn load_state() -> Result<LoadOutcome, TerrariumError> {
    let dir = state_dir()?;
    load_state_from_dir(&dir)
}

/// The saved garden, read without creating, copying or changing any file.
fn peek_state(dir: Option<&Path>) -> Option<TerrariumPersistentState> {
    let dir = match dir {
        Some(dir) => dir.to_path_buf(),
        None => dirs::data_dir()?.join(STATE_DIR_NAME),
    };
    let json = std::fs::read_to_string(state_path(&dir)).ok()?;
    parse_state(&json).ok().map(|(state, _)| state)
}

/// Reads either format. The flag says whether it was the first one.
fn parse_state(json: &str) -> Result<(TerrariumPersistentState, bool), TerrariumError> {
    #[derive(serde::Deserialize)]
    struct Header {
        version: u32,
    }
    let unreadable = |source| TerrariumError::StateDeserializeFailed { source };

    let found = serde_json::from_str::<Header>(json)
        .map_err(unreadable)?
        .version;
    if found > SUPPORTED_STATE_VERSION {
        return Err(TerrariumError::UnsupportedStateVersion {
            found,
            supported: SUPPORTED_STATE_VERSION,
        });
    }
    let first_format = found < 2;
    let mut state = if first_format {
        serde_json::from_str::<TerrariumStateV1>(json)
            .map_err(unreadable)?
            .into()
    } else {
        serde_json::from_str::<TerrariumPersistentState>(json).map_err(unreadable)?
    };
    if state.created_at.is_empty() {
        state.created_at = chrono::Utc::now().to_rfc3339();
    }
    state.time_of_day_phase %= 4;
    state.total_active_secs = state.total_active_secs.max(0.0);
    state.longest_focus_streak_secs = state.longest_focus_streak_secs.max(0.0);
    Ok((state, first_format))
}

/// Copies the old save aside under the first free name and checks the copy.
fn back_up_first_format(dir: &Path, json: &str) -> Result<(), TerrariumError> {
    for number in 1..1000 {
        let path = dir.join(match number {
            1 => "state.v1.json".to_string(),
            n => format!("state.v1.{n}.json"),
        });
        let failed = |source| TerrariumError::StateWriteFailed {
            path: path.display().to_string(),
            source,
        };
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                return file
                    .write_all(json.as_bytes())
                    .and_then(|()| file.sync_all())
                    .map_err(|source| {
                        // Half a copy must not look like the one to go back to.
                        let _ = std::fs::remove_file(&path);
                        failed(source)
                    });
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if std::fs::read(&path).is_ok_and(|kept| kept == json.as_bytes()) {
                    return Ok(());
                }
            }
            Err(error) => return Err(failed(error)),
        }
    }
    Err(TerrariumError::StateWriteFailed {
        path: dir.display().to_string(),
        source: std::io::Error::other("no free name for the backup"),
    })
}

fn load_state_from_dir(dir: &Path) -> Result<LoadOutcome, TerrariumError> {
    let final_path = state_path(dir);

    if !final_path.exists() {
        return Ok(LoadOutcome::Missing);
    }

    let loaded = std::fs::read_to_string(&final_path)
        .map_err(|source| TerrariumError::StateReadFailed {
            path: final_path.display().to_string(),
            source,
        })
        .and_then(|json| Ok((parse_state(&json)?, json)));

    match loaded {
        Ok(((state, false), _)) => Ok(LoadOutcome::Loaded(state)),
        Ok(((state, true), json)) => Ok(match back_up_first_format(dir, &json) {
            Ok(()) => LoadOutcome::Migrated(state),
            Err(error) => LoadOutcome::NotBackedUp(state, error),
        }),
        Err(error) => {
            let rejected_path = final_path.with_extension("json.rejected");
            if let Err(copy_error) = std::fs::copy(&final_path, &rejected_path) {
                warn!(
                    "Could not copy rejected state to {}: {}",
                    rejected_path.display(),
                    copy_error
                );
            }
            Ok(LoadOutcome::Rejected(error))
        }
    }
}

fn save_state(state: &TerrariumPersistentState) -> Result<(), TerrariumError> {
    let dir = state_dir()?;
    save_state_to_dir(&dir, state)
}

fn save_state_to_dir(dir: &Path, state: &TerrariumPersistentState) -> Result<(), TerrariumError> {
    std::fs::create_dir_all(dir).map_err(|e| TerrariumError::StateWriteFailed {
        path: dir.display().to_string(),
        source: e,
    })?;

    let final_path = state_path(dir);
    let sequence = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temp_path = dir.join(format!(
        "state.{}.{}.tmp.json",
        std::process::id(),
        sequence
    ));

    let json =
        serde_json::to_string_pretty(state).map_err(|e| TerrariumError::StateWriteFailed {
            path: temp_path.display().to_string(),
            source: std::io::Error::other(e),
        })?;

    let write_result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
            .map_err(|source| TerrariumError::StateWriteFailed {
                path: temp_path.display().to_string(),
                source,
            })?;
        file.write_all(json.as_bytes())
            .map_err(|source| TerrariumError::StateWriteFailed {
                path: temp_path.display().to_string(),
                source,
            })?;
        file.sync_all()
            .map_err(|source| TerrariumError::StateWriteFailed {
                path: temp_path.display().to_string(),
                source,
            })?;
        std::fs::rename(&temp_path, &final_path).map_err(|source| {
            TerrariumError::StateWriteFailed {
                path: final_path.display().to_string(),
                source,
            }
        })?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = std::fs::remove_file(&temp_path);
    }
    write_result?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::PlantSpecies;
    use crate::resources::WeatherType;
    use bevy::time::TimeUpdateStrategy;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    /// The whole app without a screen, with its garden in `dir`. Each frame lasts a minute.
    fn app_with_garden_in(dir: &Path) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            WindowPlugin::default(),
        ))
        .init_asset::<Image>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(60)))
        .insert_resource(SaveFolder(dir.to_path_buf()))
        .add_plugins(crate::plugins::TerrariumPlugin);
        app
    }

    fn title(app: &mut App) -> String {
        app.world_mut()
            .query_filtered::<&Window, With<PrimaryWindow>>()
            .single(app.world())
            .expect("one window")
            .title
            .clone()
    }

    #[test]
    fn the_window_says_so_for_as_long_as_nothing_is_saved() {
        let dir = test_dir("title");
        let mut app = app_with_garden_in(&dir);
        let plain = title(&mut app);
        for _ in 0..3 {
            app.update();
            assert_eq!(title(&mut app), plain);
        }
        // A folder in the way of the file stands for a full disk.
        std::fs::remove_file(state_path(&dir)).expect("remove save");
        std::fs::create_dir(state_path(&dir)).expect("block the save");
        for _ in 0..3 {
            app.update();
            assert_eq!(title(&mut app), format!("{plain}{NOT_SAVING}"));
        }
        std::fs::remove_dir(state_path(&dir)).expect("free the way");
        app.update();
        assert_eq!(title(&mut app), plain);
        assert!(state_path(&dir).is_file());
        cleanup(&dir);
    }

    #[test]
    fn the_window_says_so_when_the_saved_garden_is_damaged() {
        let dir = test_dir("title_damaged");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(state_path(&dir), "damaged").expect("write damaged save");
        for preview in [false, true] {
            let mut app = app_with_garden_in(&dir);
            if preview {
                app.insert_resource(GrowthPreview { days: 1.0 });
            }
            let plain = title(&mut app);
            for _ in 0..3 {
                app.update();
            }
            let expected = if preview { "" } else { NOT_SAVING };
            assert_eq!(title(&mut app), format!("{plain}{expected}"));
        }
        let kept = std::fs::read_to_string(state_path(&dir)).expect("read save");
        assert_eq!(kept, "damaged");
        cleanup(&dir);
    }

    fn approx_eq(lhs: f64, rhs: f64) {
        assert!((lhs - rhs).abs() < 1e-9, "left={lhs}, right={rhs}");
    }

    fn test_dir(name: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock before unix epoch")
            .as_nanos();
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target/test-temp")
            .join(format!(
                "desktop_terrarium_{name}_{}_{}",
                std::process::id(),
                stamp
            ))
    }

    fn cleanup(path: &Path) {
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn save_and_load_round_trip_preserves_metadata() {
        let dir = test_dir("round_trip");

        let mut state = TerrariumPersistentState {
            created_at: "2026-01-01T00:00:00Z".to_string(),
            total_active_secs: 123.5,
            longest_focus_streak_secs: 99.25,
            weather: WeatherType::Rain,
            time_of_day_phase: 3,
            ..Default::default()
        };
        state.plants[1].species = PlantSpecies::Succulent;
        state.plants[1].seed = 77;

        save_state_to_dir(&dir, &state).expect("save should succeed");
        let loaded = match load_state_from_dir(&dir).expect("load should succeed") {
            LoadOutcome::Loaded(state) => state,
            _ => panic!("state should be loaded"),
        };

        assert_eq!(loaded.version, 2);
        assert_eq!(loaded.created_at, "2026-01-01T00:00:00Z");
        approx_eq(loaded.total_active_secs, 123.5);
        approx_eq(loaded.longest_focus_streak_secs, 99.25);
        assert_eq!(loaded.weather, WeatherType::Rain);
        assert_eq!(loaded.time_of_day_phase, 3);
        assert_eq!(loaded.plants[1].species, PlantSpecies::Succulent);
        assert_eq!(loaded.plants[1].seed, 77);

        cleanup(&dir);
    }

    #[test]
    fn unsupported_state_version_is_rejected() {
        let dir = test_dir("unsupported");
        std::fs::create_dir_all(&dir).expect("create temp dir");

        let final_path = state_path(&dir);
        let payload = r#"{
  "version": 3,
  "created_at": "2026-01-01T00:00:00Z",
  "plants": [
    {"species": "Fern", "stage": 0, "growth_progress": 0.0},
    {"species": "Moss", "stage": 0, "growth_progress": 0.0},
    {"species": "Succulent", "stage": 0, "growth_progress": 0.0}
  ],
  "total_active_secs": 0.0,
  "longest_focus_streak_secs": 0.0,
  "weather": "Clear",
  "time_of_day_phase": 1
}"#;
        std::fs::write(&final_path, payload).expect("write state file");

        match load_state_from_dir(&dir).expect("load outcome") {
            LoadOutcome::Rejected(TerrariumError::UnsupportedStateVersion { found, supported }) => {
                assert_eq!(found, 3);
                assert_eq!(supported, 2);
            }
            _ => panic!("expected UnsupportedStateVersion"),
        }

        cleanup(&dir);
    }

    #[test]
    fn missing_state_file_returns_none() {
        let dir = test_dir("missing");
        std::fs::create_dir_all(&dir).expect("create temp dir");

        let loaded = load_state_from_dir(&dir).expect("load should not fail");
        assert!(matches!(loaded, LoadOutcome::Missing));

        cleanup(&dir);
    }

    #[test]
    fn rejected_saves_are_preserved_through_autosave() {
        let corrupt = b"{not valid json";
        let future_state = TerrariumPersistentState {
            version: 3,
            ..Default::default()
        };
        let future = serde_json::to_vec(&future_state).expect("serialize future state");
        for (name, payload) in [
            ("corrupt", corrupt.as_slice()),
            ("future", future.as_slice()),
        ] {
            let dir = test_dir(name);
            std::fs::create_dir_all(&dir).expect("create test dir");
            let final_path = state_path(&dir);
            std::fs::write(&final_path, payload).expect("write source save");

            let permission = match load_state_from_dir(&dir).expect("load outcome") {
                LoadOutcome::Rejected(_) => false,
                _ => panic!("save should be rejected"),
            };
            autosave_state_to_dir(&dir, &TerrariumPersistentState::default(), permission)
                .expect("blocked autosave should be harmless");

            assert_eq!(std::fs::read(&final_path).expect("read source"), payload);
            assert_eq!(
                std::fs::read(final_path.with_extension("json.rejected"))
                    .expect("read rejected copy"),
                payload
            );
            cleanup(&dir);
        }
    }

    #[test]
    fn save_writes_use_fresh_temporary_files() {
        let dir = test_dir("unique_temps");
        let state = TerrariumPersistentState::default();
        save_state_to_dir(&dir, &state).expect("first save");
        save_state_to_dir(&dir, &state).expect("second save");
        assert!(state_path(&dir).exists());
        assert_eq!(
            std::fs::read_dir(&dir).expect("read dir").count(),
            1,
            "temporary files should be renamed away"
        );
        cleanup(&dir);
    }

    #[test]
    fn failed_save_cleans_up_its_temporary_file() {
        let dir = test_dir("failed_save_cleanup");
        std::fs::create_dir_all(state_path(&dir)).expect("make final path a directory");
        assert!(save_state_to_dir(&dir, &TerrariumPersistentState::default()).is_err());
        assert_eq!(
            std::fs::read_dir(&dir).expect("read dir").count(),
            1,
            "failed writes should leave no temporary file"
        );
        cleanup(&dir);
    }

    /// Closes the window the way the app does, and stops where its runner stops.
    #[test]
    fn closing_the_window_saves_before_the_app_ends() {
        for save_allowed in [true, false] {
            let dir = test_dir("close");
            std::fs::create_dir_all(&dir).expect("create temp dir");
            let mut app = App::new();
            app.add_plugins(WindowPlugin::default())
                .insert_resource(PersistenceControl {
                    timer: Timer::from_seconds(SAVE_EVERY_SECS, TimerMode::Repeating),
                    save_allowed,
                    last_save_failed: false,
                    dir: Some(dir.clone()),
                })
                .insert_resource(BehaviorSignals {
                    total_active_secs: 77.0,
                    ..default()
                })
                .init_resource::<TerrariumPersistentState>()
                .init_resource::<WeatherState>()
                .init_resource::<TimeOfDay>();
            save_on_exit(&mut app);
            app.update();
            assert!(app.should_exit().is_none());
            assert!(!state_path(&dir).exists());

            let window = app
                .world_mut()
                .query_filtered::<Entity, With<Window>>()
                .single(app.world())
                .expect("one window");
            app.world_mut()
                .write_message(bevy::window::WindowCloseRequested { window });
            let ended = (0..5).any(|_| {
                app.update();
                app.should_exit().is_some()
            });
            assert!(ended, "closing the window ends the app");
            if save_allowed {
                match load_state_from_dir(&dir).expect("load outcome") {
                    LoadOutcome::Loaded(state) => approx_eq(state.total_active_secs, 77.0),
                    _ => panic!("the garden should be saved"),
                }
            } else {
                assert!(!state_path(&dir).exists());
            }
            cleanup(&dir);
        }
    }

    const FIRST_FORMAT: &str = include_str!("../../tests/fixtures/state-v1.json");

    #[test]
    fn an_old_garden_keeps_its_time_and_is_backed_up_first() {
        let dir = test_dir("migrate");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(state_path(&dir), FIRST_FORMAT).expect("write old save");

        let state = match load_state_from_dir(&dir).expect("load outcome") {
            LoadOutcome::Migrated(state) => state,
            _ => panic!("the old format should migrate"),
        };
        approx_eq(state.total_active_secs, 81_234.5);
        approx_eq(state.longest_focus_streak_secs, 5_400.25);
        assert_eq!(state.created_at, "2026-03-01T17:00:00+00:00");
        assert_eq!(state.weather, WeatherType::Fog);
        assert_eq!(state.time_of_day_phase, 2);
        assert_eq!(state.plants[2].species, PlantSpecies::Succulent);

        // Loading has not touched the save, and the backup is exact.
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).expect(name);
        assert_eq!(read("state.json"), FIRST_FORMAT);
        assert_eq!(read("state.v1.json"), FIRST_FORMAT);

        save_state_to_dir(&dir, &state).expect("save new format");
        let again = match load_state_from_dir(&dir).expect("load outcome") {
            LoadOutcome::Loaded(state) => state,
            _ => panic!("the new format should load"),
        };
        approx_eq(again.total_active_secs, 81_234.5);
        for (kept, plant) in state.plants.iter().zip(&again.plants) {
            assert_eq!(kept.seed, plant.seed);
        }
        assert_eq!(read("state.v1.json"), FIRST_FORMAT);
        cleanup(&dir);
    }

    #[test]
    fn a_second_old_save_never_replaces_the_first_backup() {
        let dir = test_dir("second_backup");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(dir.join("state.v1.json"), "kept").expect("write earlier backup");
        std::fs::write(state_path(&dir), FIRST_FORMAT).expect("write old save");

        for _ in 0..2 {
            let outcome = load_state_from_dir(&dir).expect("load outcome");
            assert!(matches!(outcome, LoadOutcome::Migrated(_)));
        }
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).expect(name);
        assert_eq!(read("state.v1.json"), "kept");
        assert_eq!(read("state.v1.2.json"), FIRST_FORMAT);
        assert!(!dir.join("state.v1.3.json").exists());
        cleanup(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn an_old_garden_that_cannot_be_copied_is_shown_but_not_written_over() {
        use std::os::unix::fs::PermissionsExt;
        let dir = test_dir("no_copy");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(state_path(&dir), FIRST_FORMAT).expect("write old save");
        let allow = |mode| {
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).expect("mode")
        };
        allow(0o500);
        let outcome = load_state_from_dir(&dir).expect("load outcome");
        allow(0o700);
        match outcome {
            LoadOutcome::NotBackedUp(state, _) => approx_eq(state.total_active_secs, 81_234.5),
            _ => panic!("the old garden should still be shown"),
        }
        assert!(!dir.join("state.v1.json").exists());
        cleanup(&dir);
    }

    #[test]
    fn a_damaged_old_save_stays_untouched() {
        let dir = test_dir("damaged");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let damaged = &FIRST_FORMAT[..FIRST_FORMAT.len() / 2];
        std::fs::write(state_path(&dir), damaged).expect("write damaged save");
        let outcome = load_state_from_dir(&dir).expect("load outcome");
        assert!(matches!(outcome, LoadOutcome::Rejected(_)));
        let kept = std::fs::read_to_string(state_path(&dir)).expect("read save");
        assert_eq!(kept, damaged);
        cleanup(&dir);
    }
}
