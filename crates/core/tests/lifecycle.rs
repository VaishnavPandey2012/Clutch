use anyhow::Result;
use clutch_core::{Config, Engine, Event, Session};
use rusqlite::Connection;

fn detected(game: &str) -> Event {
    Event::Detected(Some(game.into()))
}

#[test]
fn detector_transitions_obey_stop_and_explicit_auto_lock() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("data/clutch.db");
    let mut engine = Engine::open(&path)?;
    engine.save_config(Config {
        auto_lock: vec!["A".into()],
        ..Default::default()
    })?;
    engine.update(detected("A"))?;
    assert!(engine.locked());
    engine.update(Event::ToggleLock)?;
    engine.update(detected("A"))?;
    assert!(
        !engine.locked(),
        "duplicate event must respect manual unlock"
    );
    engine.update(Event::Stop)?;
    engine.update(detected("A"))?;
    assert!(engine.active().is_none());
    engine.update(Event::Detected(None))?;
    engine.update(detected("A"))?;
    assert!(engine.locked());
    engine.update(detected("B"))?;
    assert!(!engine.locked());
    engine.update(Event::Detected(None))?;
    assert_eq!(
        engine
            .history()?
            .iter()
            .map(|s| &s.game)
            .collect::<Vec<_>>(),
        ["B", "A", "A"]
    );
    Ok(())
}

#[test]
fn manual_tracking_ignores_detector_and_detection_preference() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let mut engine = Engine::open(&directory.path().join("clutch.db"))?;
    engine.update(Event::Start("A".into()))?;
    engine.update(detected("B"))?;
    engine.update(Event::Detected(None))?;
    engine.update(Event::ToggleLock)?;
    let config = Config {
        detection: false,
        ..Default::default()
    };
    engine.save_config(config.clone())?;
    assert!(engine.locked());
    assert_eq!(engine.active().unwrap().game, "A");
    engine.update(Event::Stop)?;
    assert!(!engine.locked());
    engine.update(detected("B"))?;
    assert!(engine.active().is_none());
    engine.save_config(Config::default())?;
    engine.update(detected("B"))?;
    engine.save_config(config)?;
    assert!(engine.active().is_none());
    assert_eq!(engine.history()?.len(), 2);
    Ok(())
}

#[test]
fn export_and_delete_only_completed_sessions() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("clutch.db");
    let export = directory.path().join("export.json");
    let mut engine = Engine::open(&path)?;
    engine.update(Event::Start("Quiz ♟".into()))?;
    engine.update(Event::Start("B".into()))?;
    engine.export(&export)?;
    engine.clear_history()?;
    assert!(engine.history()?.is_empty());
    assert!(engine.export(&export).is_err());
    let saved: Vec<Session> = serde_json::from_reader(std::fs::File::open(export)?)?;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].game, "Quiz ♟");
    assert!(saved[0].manual);
    engine.update(Event::Shutdown)?;
    drop(engine);
    let history = Engine::open(&path)?.history()?;
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].game, "B");
    assert!(!history[0].recovered);
    Ok(())
}

#[test]
fn a_second_instance_cannot_recover_a_running_session() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("clutch.db");
    let mut engine = Engine::open(&path)?;
    engine.update(detected("A"))?;
    assert!(Engine::open(&path).is_err());
    assert!(engine.history()?.is_empty());
    engine.update(Event::Shutdown)?;
    Ok(())
}

#[test]
fn rejected_switch_keeps_database_and_runtime_in_sync() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("clutch.db");
    let mut engine = Engine::open(&path)?;
    engine.update(detected("A"))?;
    engine.update(Event::ToggleLock)?;
    Connection::open(&path)?.execute_batch(
        "CREATE TRIGGER fail BEFORE INSERT ON sessions
         BEGIN SELECT RAISE(FAIL,'simulated failure'); END;",
    )?;
    assert!(engine.update(detected("B")).is_err());
    assert_eq!(engine.active().unwrap().game, "A");
    assert!(engine.history()?.is_empty());
    assert!(engine.locked());
    engine.update(Event::Stop)?;
    assert_eq!(engine.history()?.len(), 1);
    Ok(())
}

#[test]
fn migration_defaults_and_invalid_configuration() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("clutch.db");
    drop(Engine::open(&path)?);
    let db = Connection::open(&path)?;
    db.execute(
        "INSERT INTO settings VALUES (1, ?1)",
        [r#"{"opacity":0.6}"#],
    )?;
    let mut engine = Engine::open(&path)?;
    assert_eq!(engine.config().opacity, 0.6);
    assert_eq!(engine.config().shortcuts, Config::default().shortcuts);
    let invalid = Config {
        opacity: f32::NAN,
        ..Default::default()
    };
    assert!(engine.save_config(invalid).is_err());
    assert_eq!(engine.config().opacity, 0.6);
    drop(engine);
    db.pragma_update(None, "user_version", 2)?;
    assert!(Engine::open(&path).is_err());
    Ok(())
}

#[test]
fn hide_mode_settings_survive_restart_but_reject_blank_displays() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.db");
    let mut engine = Engine::open(&path)?;
    let mut cfg = engine.config().clone();
    cfg.hud.corner = clutch_core::Corner::BottomRight;
    cfg.hud.opacity = 0.0;
    cfg.hud.stacked = true;
    cfg.hud.cpu = false;
    engine.save_config(cfg.clone())?;
    drop(engine);
    let mut reopened = Engine::open(&path)?;
    assert_eq!(reopened.config(), &cfg);
    cfg.hud.ram = false;
    assert!(reopened.save_config(cfg).is_err());
    assert!(reopened.config().hud.ram);
    Ok(())
}
