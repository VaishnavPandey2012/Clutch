//! Local-first game sessions. Send `Tick` about once per second and
//! `Shutdown` before closing. All reads reflect the last accepted event.

mod hud;
mod storage;
pub use hud::{Corner, Hud};

use std::{
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use storage::Storage;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub detection: bool,
    /// Display name and executable name for each custom game.
    pub games: Vec<(String, String)>,
    /// Only titles explicitly enabled by the user start Lock In automatically.
    pub auto_lock: Vec<String>,
    /// Zero disables the focus timer.
    pub focus_minutes: u32,
    pub show_metrics: bool,
    pub show_media: bool,
    pub hud: Hud,
    pub suggestions: bool,
    pub opacity: f32,
    /// Overlay, Lock In, play/pause and performance. Empty bindings are off.
    pub shortcuts: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            detection: true,
            games: vec![],
            auto_lock: vec![],
            focus_minutes: 0,
            show_metrics: true,
            show_media: true,
            hud: Hud::default(),
            suggestions: true,
            opacity: 0.9,
            shortcuts: if cfg!(target_os = "macos") {
                [
                    "Ctrl+Option+Shift+Space",
                    "Ctrl+Option+L",
                    "Ctrl+Option+M",
                    "Ctrl+Option+P",
                ]
            } else {
                ["Alt+Shift+Space", "Alt+L", "Alt+M", "Alt+P"]
            }
            .map(String::from)
            .into(),
        }
    }
}

impl Config {
    fn validate(&self) -> Result<()> {
        ensure!(
            self.hud.has_metrics(),
            "Select at least one reading for Hide Mode"
        );
        ensure!(
            (12..=24).contains(&self.hud.size) && (0.0..=1.0).contains(&self.hud.opacity),
            "Invalid Hide Mode preferences"
        );
        ensure!(
            (0.5..=1.0).contains(&self.opacity),
            "Opacity must be 50–100%"
        );
        ensure!(self.shortcuts.len() == 4, "Expected four shortcut slots");
        for (name, executable) in &self.games {
            ensure!(
                !name.trim().is_empty() && !executable.trim().is_empty(),
                "Provide both a game name and executable"
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub game: String,
    /// Unix timestamp in seconds. Elapsed times use a monotonic clock.
    pub started_at: i64,
    pub duration_secs: u64,
    pub focus_secs: u64,
    pub manual: bool,
    pub recovered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Start(String),
    Stop,
    Detected(Option<String>),
    ToggleLock,
    Tick,
    Shutdown,
}

#[derive(Clone)]
struct Recording {
    session: Session,
    duration: Duration,
    focus: Duration,
    checkpoint: Duration,
}

/// Lock In only affects the app's presentation. Derive overrides from
/// `locked()` without mutating preferences or OS settings. Losing this
/// transient state on a crash therefore restores the latest preferences.
#[derive(Clone, Default)]
struct State {
    recording: Option<Recording>,
    lock_elapsed: Option<Duration>,
    suppressed: Option<String>,
}

const CHECKPOINT: Duration = Duration::from_secs(15);
const SUSPEND_GAP: Duration = Duration::from_secs(30);

impl State {
    fn advance(&mut self, delta: Duration, config: &Config) {
        // Ignore long gaps between ticks rather than billing sleep as playtime.
        let elapsed = if delta > SUSPEND_GAP {
            Duration::ZERO
        } else {
            delta
        };
        let mut focused = Duration::ZERO;
        if let Some(previous) = self.lock_elapsed {
            let limit = match config.focus_minutes {
                0 => Duration::MAX,
                minutes => Duration::from_secs(u64::from(minutes) * 60),
            };
            focused = elapsed.min(limit.saturating_sub(previous));
            self.lock_elapsed = (previous + focused < limit).then_some(previous + focused);
        }
        if let Some(r) = &mut self.recording {
            r.duration += elapsed;
            r.focus += focused;
            r.session.duration_secs = r.duration.as_secs();
            r.session.focus_secs = r.focus.as_secs();
        }
    }

    fn end(&mut self) -> Option<Session> {
        let recording = self.recording.take()?;
        self.lock_elapsed = None;
        Some(recording.session)
    }

    fn start(&mut self, game: String, manual: bool, config: &Config) -> Result<()> {
        let game = game.trim().to_owned();
        ensure!(!game.is_empty(), "Enter a game name");
        self.suppressed = None;
        if config.auto_lock.contains(&game) {
            self.lock_elapsed.get_or_insert(Duration::ZERO);
        }
        self.recording = Some(Recording {
            session: Session {
                game,
                started_at: SystemTime::now()
                    .duration_since(UNIX_EPOCH)?
                    .as_secs()
                    .try_into()?,
                duration_secs: 0,
                focus_secs: 0,
                manual,
                recovered: false,
            },
            duration: Duration::ZERO,
            focus: Duration::ZERO,
            checkpoint: Duration::ZERO,
        });
        Ok(())
    }

    fn transition(&mut self, event: Event, config: &Config) -> Result<Option<Session>> {
        let mut completed = None;
        match event {
            Event::Start(game) => {
                completed = self.end();
                self.start(game, true, config)?;
            }
            Event::Stop => {
                completed = self.end();
                if let Some(session) = &completed {
                    self.suppressed = Some(session.game.clone());
                }
            }
            Event::Detected(game) => {
                if !config.detection || self.recording.as_ref().is_some_and(|r| r.session.manual) {
                    return Ok(None);
                }
                let detected = game.as_deref().map(str::trim);
                if self
                    .suppressed
                    .as_deref()
                    .is_some_and(|name| Some(name) == detected)
                {
                    return Ok(None);
                }
                self.suppressed = None;
                if self.recording.as_ref().map(|r| r.session.game.as_str()) != detected {
                    completed = self.end();
                    if let Some(title) = game {
                        self.start(title, false, config)?;
                    }
                }
            }
            Event::ToggleLock => {
                self.lock_elapsed = self.lock_elapsed.is_none().then_some(Duration::ZERO);
            }
            Event::Tick => {}
            Event::Shutdown => {
                completed = self.end();
                self.lock_elapsed = None;
            }
        }
        Ok(completed)
    }
}

pub struct Engine {
    storage: Storage,
    state: State,
    config: Config,
    last_tick: Instant,
}

impl Engine {
    pub fn open(path: &Path) -> Result<Self> {
        let (storage, config) = Storage::open(path)?;
        Ok(Self {
            storage,
            state: State::default(),
            config,
            last_tick: Instant::now(),
        })
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn save_config(&mut self, config: Config) -> Result<()> {
        config.validate()?;
        if self.config == config {
            return Ok(());
        }
        let now = Instant::now();
        let mut next = self.state.clone();
        next.advance(now.duration_since(self.last_tick), &self.config);
        next.advance(Duration::ZERO, &config);
        let completed =
            if !config.detection && next.recording.as_ref().is_some_and(|r| !r.session.manual) {
                next.end()
            } else {
                None
            };
        self.storage.save(Some(&config), completed.as_ref(), None)?;
        self.config = config;
        self.state = next;
        self.last_tick = now;
        Ok(())
    }

    pub fn update(&mut self, event: Event) -> Result<()> {
        self.update_at(event, Instant::now())
    }

    fn update_at(&mut self, event: Event, now: Instant) -> Result<()> {
        // Commit disk changes before exposing the new state. A failed switch
        // leaves both SQLite and the live timer on the original session.
        let mut next = self.state.clone();
        next.advance(now.duration_since(self.last_tick), &self.config);
        let completed = next.transition(event, &self.config)?;
        let starting = self.state.recording.is_none() || completed.is_some();
        if let Some(r) = &mut next.recording {
            if starting {
                self.storage
                    .save(None, completed.as_ref(), Some(&r.session))?;
            } else if r.duration - r.checkpoint >= CHECKPOINT {
                self.storage.checkpoint(&r.session)?;
                r.checkpoint = r.duration;
            }
        } else if completed.is_some() {
            self.storage.save(None, completed.as_ref(), None)?;
        }
        self.state = next;
        self.last_tick = now;
        Ok(())
    }

    pub fn active(&self) -> Option<Session> {
        self.state.recording.as_ref().map(|r| r.session.clone())
    }

    pub fn locked(&self) -> bool {
        self.state.lock_elapsed.is_some()
    }

    pub fn focus_secs(&self) -> u64 {
        self.state.lock_elapsed.unwrap_or_default().as_secs()
    }

    /// Completed sessions, newest first.
    pub fn history(&self) -> Result<Vec<Session>> {
        self.storage.history()
    }

    /// Creates a JSON array of completed sessions. Never replaces a file.
    pub fn export(&self, path: &Path) -> Result<()> {
        let json = serde_json::to_vec_pretty(&self.history()?)?;
        use std::io::Write;
        let mut file = std::fs::File::create_new(path)?;
        file.write_all(&json)?;
        file.sync_all()?;
        Ok(())
    }

    /// Deletes only completed sessions and preserves the running timer.
    pub fn clear_history(&mut self) -> Result<()> {
        self.storage.clear_history()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tick(engine: &mut Engine, seconds: u64, event: Event) {
        engine
            .update_at(event, engine.last_tick + Duration::from_secs(seconds))
            .unwrap();
    }

    #[test]
    fn lock_can_precede_session_and_expires_exactly_between_ticks() {
        let directory = tempfile::tempdir().unwrap();
        let mut engine = Engine::open(&directory.path().join("test.sqlite")).unwrap();
        engine
            .save_config(Config {
                focus_minutes: 1,
                ..Default::default()
            })
            .unwrap();
        tick(&mut engine, 0, Event::ToggleLock);
        tick(&mut engine, 20, Event::Start("Chess".into()));
        tick(&mut engine, 25, Event::Tick);
        assert_eq!(engine.focus_secs(), 45);
        tick(&mut engine, 30, Event::Tick);
        assert!(!engine.locked());
        assert_eq!(engine.focus_secs(), 0);
        let active = engine.active().unwrap();
        assert_eq!(active.duration_secs, 55);
        assert_eq!(active.focus_secs, 40);
    }

    #[test]
    fn suspend_gaps_and_multiple_focus_intervals() {
        let directory = tempfile::tempdir().unwrap();
        let mut engine = Engine::open(&directory.path().join("test.sqlite")).unwrap();
        tick(&mut engine, 0, Event::Start("Practice".into()));
        tick(&mut engine, 5, Event::ToggleLock);
        tick(&mut engine, 12, Event::Tick);
        tick(&mut engine, 3600, Event::Tick);
        tick(&mut engine, 2, Event::ToggleLock);
        tick(&mut engine, 1, Event::ToggleLock);
        tick(&mut engine, 9, Event::Shutdown);
        let session = &engine.history().unwrap()[0];
        assert_eq!(session.duration_secs, 29);
        assert_eq!(session.focus_secs, 23);
        assert!(!engine.locked());
    }

    #[test]
    fn crash_recovers_only_persisted_elapsed_time_and_latest_preferences() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("test.sqlite");
        let mut engine = Engine::open(&path).unwrap();
        engine.update(Event::Start("Chess".into())).unwrap();
        engine.update(Event::ToggleLock).unwrap();
        let config = Config {
            show_metrics: false,
            ..Default::default()
        };
        engine.save_config(config.clone()).unwrap();
        tick(&mut engine, 17, Event::Tick);
        tick(&mut engine, 10, Event::Tick);
        assert_eq!(engine.active().unwrap().duration_secs, 27);
        drop(engine);
        let engine = Engine::open(&path).unwrap();
        assert_eq!(engine.config(), &config);
        assert!(!engine.locked());
        assert!(engine.active().is_none());
        let recovered = &engine.history().unwrap()[0];
        assert_eq!(recovered.duration_secs, 17);
        assert_eq!(recovered.focus_secs, 17);
        assert!(recovered.recovered);
    }
}
