#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod dashboard;
mod hide_mode;
mod pages;
mod theme;

use anyhow::{Context as _, Result};
use chrono::Local;
use clutch_core::{Config, Engine, Event, Session};
use clutch_platform::{Hotkeys, Media, Platform, Snapshot};
use directories::ProjectDirs;
use eframe::egui::*;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::mpsc::{self, Receiver, SyncSender},
    time::{Duration, Instant},
};
use theme::*;

#[derive(PartialEq, Eq, Clone, Copy)]
enum Page {
    Overview,
    Library,
    Sessions,
    Performance,
    Settings,
}
#[derive(PartialEq, Eq, Clone, Copy)]
enum Overlay {
    Hidden,
    Interactive,
    Hud,
}
enum Dialog {
    Start,
    Clear,
    Recap(Session),
}

type Scan = (Vec<(String, String)>, bool, bool);

struct App {
    engine: Engine,
    directory: PathBuf,
    history: Vec<Session>,
    hotkeys: Option<Hotkeys>,
    conflicts: Vec<String>,
    bindings: Vec<String>,
    scan: SyncSender<Scan>,
    samples: Receiver<(bool, Snapshot)>,
    metrics: VecDeque<Snapshot>,
    media: SyncSender<Media>,
    feedback: Receiver<Result<(), String>>,
    next_scan: Instant,
    next_tick: Instant,
    notice: Option<(String, Instant)>,
    error: Option<String>,
    page: Page,
    overlay: Overlay,
    hud_visible: bool,
    dialog: Option<Dialog>,
    manual: String,
    game: String,
    exe: String,
    search: String,
    ridge: TextureHandle,
    logo: TextureHandle,
}

impl App {
    fn new(ctx: &Context, directory: PathBuf, engine: Engine) -> Result<Self> {
        configure(ctx);
        let wake = ctx.clone();
        let (hotkeys, conflicts) = match Hotkeys::with_waker(move || wake.request_repaint()) {
            Ok(mut keys) => {
                let errors = keys.set(&engine.config().shortcuts);
                (Some(keys), errors)
            }
            Err(err) => (None, vec![err]),
        };
        // Bound both work queues. Slow OS APIs must never block the UI thread.
        let (scan, requests) = mpsc::sync_channel::<Scan>(1);
        let (send, samples) = mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let mut platform = Platform::new();
            while let Ok((games, enabled, clock)) = requests.recv() {
                platform.set_clock(clock);
                let sample = platform.poll(&games, enabled);
                if send.send((enabled, sample)).is_err() {
                    break;
                }
                repaint.request_repaint();
            }
        });
        let (media, controls) = mpsc::sync_channel(2);
        let (report, feedback) = mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            while let Ok(action) = controls.recv() {
                if report.send(clutch_platform::media(action)).is_err() {
                    break;
                }
                repaint.request_repaint();
            }
        });
        Ok(Self {
            history: engine.history()?,
            bindings: engine.config().shortcuts.clone(),
            engine,
            directory,
            hotkeys,
            conflicts,
            scan,
            samples,
            media,
            feedback,
            metrics: VecDeque::new(),
            next_scan: Instant::now(),
            next_tick: Instant::now(),
            page: Page::Overview,
            overlay: Overlay::Hidden,
            hud_visible: false,
            dialog: None,
            manual: String::new(),
            game: String::new(),
            exe: String::new(),
            search: String::new(),
            notice: None,
            error: None,
            ridge: texture(ctx, "ridge", include_bytes!("../../../assets/ridge.png"))?,
            logo: texture(ctx, "logo", ICON)?,
        })
    }

    fn notify(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), Instant::now() + Duration::from_secs(5)));
    }

    fn reload(&mut self) {
        match self.engine.history() {
            Ok(history) => self.history = history,
            Err(err) => self.error = Some(err.to_string()),
        }
    }

    fn event(&mut self, event: Event) {
        let before = self.engine.active();
        let was_locked = self.engine.locked();
        let manual_stop = event == Event::Stop;
        if let Err(err) = self.engine.update(event) {
            self.error = Some(err.to_string());
            return;
        }
        if before.as_ref().is_some_and(|old| {
            self.engine
                .active()
                .is_none_or(|new| new.started_at != old.started_at || new.game != old.game)
        }) {
            self.reload();
            if manual_stop {
                self.dialog = self.history.first().cloned().map(Dialog::Recap);
            }
        }
        if was_locked && !self.engine.locked() {
            self.notify("Lock In ended. Your widget settings are restored.");
        }
    }

    fn save(&mut self, config: Config) {
        let keys_changed = self.engine.config().shortcuts != config.shortcuts;
        let detection_changed = self.engine.config().detection != config.detection;
        if let Err(err) = self.engine.save_config(config) {
            self.error = Some(err.to_string());
            return;
        }
        if keys_changed && let Some(keys) = &mut self.hotkeys {
            self.conflicts = keys.set(&self.engine.config().shortcuts);
        }
        if detection_changed {
            self.reload();
        }
        self.next_scan = Instant::now();
    }

    fn toggle(&mut self, mode: Overlay) {
        self.overlay = if self.overlay == mode {
            Overlay::Hidden
        } else {
            mode
        };
    }

    fn control(&mut self, action: Media) {
        if self.media.try_send(action).is_err() {
            self.notify("The media player is busy. Try again shortly.");
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let now = Instant::now();
        let previous = self.overlay;
        while let Some(index) = self.hotkeys.as_ref().and_then(Hotkeys::poll) {
            match index {
                0 => self.toggle(Overlay::Interactive),
                1 => self.event(Event::ToggleLock),
                2 => self.control(Media::PlayPause),
                3 => self.toggle(Overlay::Hud),
                _ => (),
            }
        }
        if now >= self.next_tick {
            self.event(Event::Tick);
            self.next_tick = now + Duration::from_secs(1);
        }
        if now >= self.next_scan {
            let cfg = self.engine.config();
            let _ = self
                .scan
                .try_send((cfg.games.clone(), cfg.detection, cfg.hud.clock));
            self.next_scan = now + Duration::from_secs(3);
        }
        while let Ok((enabled, sample)) = self.samples.try_recv() {
            if enabled && self.engine.config().detection {
                self.event(Event::Detected(sample.game.clone()));
            }
            if self.metrics.len() >= 60 {
                self.metrics.pop_front();
            }
            self.metrics.push_back(sample);
        }
        while let Ok(result) = self.feedback.try_recv() {
            self.notify(result.err().unwrap_or_else(|| "Media command sent".into()));
        }
        if self.notice.as_ref().is_some_and(|(_, end)| *end <= now) {
            self.notice = None;
        }
        if previous != self.overlay || self.overlay != Overlay::Hidden {
            ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
        }
        let wake =
            if self.engine.active().is_some() || self.engine.locked() || self.notice.is_some() {
                self.next_tick.min(self.next_scan)
            } else {
                self.next_scan
            };
        ctx.request_repaint_after(wake.saturating_duration_since(Instant::now()));
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().minimized != Some(true)) {
            self.shell(ui);
            self.dialogs(&ctx);
        }
        self.draw_overlay(&ctx);
    }

    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if let Err(err) = self.engine.update(Event::Shutdown) {
            eprintln!("Could not finalize session: {err}");
        }
    }
}

const ICON: &[u8] = include_bytes!("../../../assets/clutch.png");

fn run() -> Result<()> {
    let directory = ProjectDirs::from("app", "Clutch", "Clutch")
        .context("Cannot locate the local data folder")?
        .data_local_dir()
        .to_path_buf();
    std::fs::create_dir_all(&directory)?;
    let engine = Engine::open(&directory.join("clutch.sqlite3"))?;
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1140., 800.])
            .with_min_inner_size([900., 600.])
            .with_icon(eframe::icon_data::from_png_bytes(ICON)?),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Clutch",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, directory, engine)?))),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

fn main() {
    if let Err(err) = run() {
        eprintln!("{err:#}");
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
            let msg: Vec<u16> = format!("{err:#}\0").encode_utf16().collect();
            // SAFETY: Both input strings are NUL terminated and live through the call.
            unsafe {
                MessageBoxW(
                    std::ptr::null_mut(),
                    msg.as_ptr(),
                    windows_sys::w!("Clutch"),
                    MB_ICONERROR,
                );
            }
        }
        std::process::exit(1);
    }
}
