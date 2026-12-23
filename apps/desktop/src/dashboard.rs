use super::*;
use chrono::Datelike;

const NAV: [(Page, &str, &str); 5] = [
    (Page::Overview, ic::SQUARES_FOUR, "Overview"),
    (Page::Library, ic::GAME_CONTROLLER, "Games"),
    (Page::Sessions, ic::CLOCK_COUNTER_CLOCKWISE, "Sessions"),
    (Page::Performance, ic::CHART_LINE, "Performance"),
    (Page::Settings, ic::GEAR_SIX, "Settings"),
];

impl App {
    pub fn shell(&mut self, ui: &mut Ui) {
        let bounds = ui.max_rect();
        ui.painter().rect_filled(bounds, 0., BG);
        let mut side = bounds;
        side.max.x = side.min.x + if bounds.width() < 1020. { 183. } else { 205. };
        ui.painter()
            .rect_filled(side, 0., Color32::from_rgb(16, 18, 25));
        ui.painter()
            .vline(side.right(), side.y_range(), Stroke::new(1., EDGE));
        area(ui, side.shrink2(vec2(14., 22.)), "nav", |ui| {
            ui.horizontal(|ui| {
                ui.add_space(5.);
                ui.image((self.logo.id(), vec2(38., 38.)));
                ui.label(title("Clutch", 25.));
            });
            ui.add_space(33.);
            for (page, icon, text) in NAV {
                let selected = self.page == page;
                let color = if selected { LIME } else { MUTED };
                let label = RichText::new(format!("{icon}   {text}"))
                    .size(16.)
                    .color(color);
                let mut b = Button::new(label)
                    .min_size(vec2(ui.available_width(), 43.))
                    .corner_radius(9);
                b = if selected {
                    b.fill(Color32::from_rgb(34, 47, 30))
                } else {
                    b.frame(false)
                };
                if ui.add(b).clicked() {
                    self.page = page;
                }
            }
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                ui.label(small(format!("   Clutch   v{}", env!("CARGO_PKG_VERSION"))));
                ui.label(
                    RichText::new(format!("  {}  Local only", ic::SHIELD_CHECK))
                        .size(14.)
                        .color(MUTED),
                )
                .on_hover_text("Session history stays on this device.");
            });
        });
        let mut body = bounds;
        body.min.x = side.max.x;
        let pad = if bounds.width() < 1020. { 20. } else { 30. };
        area(ui, body.shrink2(vec2(pad, 0.)), "content", |ui| {
            ui.add_space(20.);
            ui.horizontal(|ui| {
                let name = NAV.iter().find(|n| n.0 == self.page).unwrap().2;
                ui.label(title(name, 27.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let key = self.engine.config().shortcuts[0].clone();
                    let label = if self.overlay == Overlay::Interactive {
                        "Close overlay"
                    } else {
                        "Open overlay"
                    };
                    if button(ui, format!("{}  {label}", ic::BROWSERS), false) {
                        self.toggle(Overlay::Interactive);
                    }
                    let hide = if self.overlay == Overlay::Hud {
                        "Exit Hide Mode"
                    } else {
                        "Hide Mode"
                    };
                    if button(ui, format!("{}  {hide}", ic::EYE_SLASH), false) {
                        self.toggle(Overlay::Hud);
                    }
                    if !self.conflicts.is_empty() {
                        if ui
                            .link(RichText::new("Shortcut issue").color(AMBER))
                            .clicked()
                        {
                            self.page = Page::Settings;
                        }
                    } else if !key.is_empty() {
                        ui.label(small(key.replace('+', " + ")));
                    }
                });
            });
            ui.add_space(6.);
            if let Some(err) = self.error.clone() {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(AMBER, err);
                    if ui.button("Dismiss").clicked() {
                        self.error = None;
                    }
                });
            }
            if let Some((msg, _)) = &self.notice {
                ui.colored_label(LILAC, msg);
            }
            ScrollArea::vertical()
                .id_salt(self.page as u8)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 16.;
                    match self.page {
                        Page::Overview => self.dashboard(ui),
                        Page::Performance => self.performance(ui, true),
                        Page::Library => self.library(ui),
                        Page::Sessions => self.sessions(ui),
                        Page::Settings => self.settings(ui),
                    }
                    ui.add_space(12.);
                });
        });
    }

    fn dashboard(&mut self, ui: &mut Ui) {
        let active = self.engine.active();
        let locked = self.engine.locked();
        let (hero, _) = ui.allocate_exact_size(vec2(ui.available_width(), 228.), Sense::hover());
        Image::new((self.ridge.id(), hero.size()))
            .corner_radius(16)
            .paint_at(ui, hero);
        area(ui, hero.shrink2(vec2(28., 24.)), "hero", |ui| {
            ui.spacing_mut().item_spacing.y = 9.;
            let state = match &active {
                Some(s) if s.manual => "MANUAL SESSION",
                Some(_) => "GAME DETECTED",
                None if self.engine.config().detection => "AUTO-DETECTION ON",
                None => "MANUAL MODE",
            };
            ui.label(title(format!("{}  {state}", ic::GAME_CONTROLLER), 13.).color(LIME));
            ui.set_max_width(hero.width() * 0.62);
            let game = active
                .as_ref()
                .map(|s| s.game.as_str())
                .unwrap_or("No game running");
            ui.add(Label::new(title(game, if hero.width() > 750. { 34. } else { 29. })).truncate());
            ui.horizontal(|ui| {
                ui.label(RichText::new(ic::TIMER).size(20.).color(MUTED));
                ui.label(
                    RichText::new(clock(active.as_ref().map_or(0, |s| s.duration_secs)))
                        .monospace()
                        .size(19.),
                );
                if locked {
                    ui.colored_label(
                        LIME,
                        format!("  Focus  {}", clock(self.engine.focus_secs())),
                    );
                } else {
                    ui.label(small("Session time"));
                }
            });
            ui.add_space(12.);
            ui.horizontal(|ui| {
                self.lock_button(ui);
                if active.is_some() {
                    if button(ui, format!("{}  End session", ic::STOP), false) {
                        self.event(Event::Stop);
                    }
                } else if button(ui, format!("{}  Start session", ic::PLAY), false) {
                    self.dialog = Some(Dialog::Start);
                }
            });
        });
        let cfg = self.engine.config();
        let metrics = cfg.show_metrics;
        let media = cfg.show_media && !locked;
        if metrics || media {
            let (mut row, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 178.), Sense::hover());
            let mut right = row;
            if metrics && media {
                row.max.x = row.left() + row.width() * 0.59 - 8.;
                right.min.x = row.right() + 16.;
            }
            if metrics {
                area(ui, row, "performance", |ui| self.performance(ui, false));
            }
            if media {
                area(ui, right, "media", |ui| self.player(ui));
            }
        }
        let (mut row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 199.), Sense::hover());
        let mut right = row;
        row.max.x = row.left() + row.width() * 0.59 - 8.;
        right.min.x = row.right() + 16.;
        area(ui, row, "week", |ui| self.week(ui));
        area(ui, right, "recent", |ui| {
            card().show(ui, |ui| {
                ui.set_min_size(vec2(ui.available_width(), 157.));
                ui.horizontal(|ui| {
                    ui.label(title("Recent sessions", 16.));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.link("View all").clicked() {
                            self.page = Page::Sessions;
                        }
                    });
                });
                if self.history.is_empty() {
                    ui.add_space(6.);
                    ui.label(small(if self.engine.config().detection {
                        "Launch a supported game or start a session to see it here."
                    } else {
                        "Start a session to see it here."
                    }));
                    if ui
                        .link(format!("Browse games  {}", ic::ARROW_UP_RIGHT))
                        .clicked()
                    {
                        self.page = Page::Library;
                    }
                } else {
                    ui.spacing_mut().item_spacing.y = 5.;
                    for session in self.history.iter().take(3) {
                        ui.horizontal(|ui| {
                            ui.label(small(short(session.duration_secs)));
                            if ui
                                .add(Label::new(&session.game).truncate().sense(Sense::click()))
                                .clicked()
                            {
                                self.dialog = Some(Dialog::Recap(session.clone()));
                            }
                        });
                    }
                }
            });
        });
        if !locked && self.engine.config().suggestions {
            let suggestion = if active.is_some_and(|s| s.duration_secs >= 3600) {
                "You’ve been playing for an hour or more. Consider a short break."
            } else if self
                .metrics
                .back()
                .and_then(|m| m.ram)
                .is_some_and(|v| v > 90.)
            {
                "System memory is above 90%. Closing unused apps may free up space."
            } else {
                "Lock In hides media and tips, tracks focus time and restores your layout when you finish."
            };
            ui.label(small(format!("{}   {suggestion}", ic::LIGHTNING)));
        }
    }

    pub fn lock_button(&mut self, ui: &mut Ui) {
        let text = if self.engine.locked() {
            "End Lock In"
        } else {
            "Lock In"
        };
        if button(ui, format!("{}  {text}", ic::LIGHTNING), true) {
            self.event(Event::ToggleLock);
        }
    }

    pub fn controls(&mut self, ui: &mut Ui) {
        for (action, icon, tip, main) in [
            (Media::Previous, ic::SKIP_BACK, "Previous track", false),
            (Media::PlayPause, ic::PLAY_PAUSE, "Play or pause", true),
            (Media::Next, ic::SKIP_FORWARD, "Next track", false),
        ] {
            let b = Button::new(
                RichText::new(icon)
                    .size(21.)
                    .color(if main { BG } else { WHITE }),
            )
            .min_size(vec2(44., 42.))
            .corner_radius(22)
            .fill(if main { WHITE } else { RAISED });
            if ui.add(b).on_hover_text(tip).clicked() {
                self.control(action);
            }
        }
    }
    fn player(&mut self, ui: &mut Ui) {
        card().show(ui, |ui| {
            ui.set_min_size(vec2(ui.available_width(), 136.));
            ui.label(title("Media controls", 16.));
            ui.horizontal(|ui| {
                ui.label(RichText::new(ic::VINYL_RECORD).size(33.).color(LILAC));
                ui.label(small("System player"));
            });
            ui.horizontal(|ui| self.controls(ui));
        });
    }
    fn performance(&mut self, ui: &mut Ui, full: bool) {
        card().show(ui, |ui| {
            ui.set_min_size(vec2(ui.available_width(), 136.));
            ui.horizontal(|ui| {
                ui.label(title("System load", 16.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !full
                        && ui
                            .link(format!("Details  {}", ic::ARROW_UP_RIGHT))
                            .clicked()
                    {
                        self.page = Page::Performance;
                    }
                    if full {
                        ui.label(small("Last 60 samples   ·   3s interval"));
                    }
                });
            });
            ui.columns(2, |cols| {
                for (i, (label, icon, color)) in
                    [("CPU", ic::CPU, LIME), ("RAM", ic::MEMORY, LILAC)]
                        .into_iter()
                        .enumerate()
                {
                    let ui = &mut cols[i];
                    let metric = |s: &Snapshot| if i == 0 { s.cpu } else { s.ram };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(icon).size(19.).color(color));
                        ui.label(small(label));
                        ui.label(title(pct(self.metrics.back().and_then(metric)), 22.));
                    });
                    let (r, _) = ui.allocate_exact_size(
                        vec2(ui.available_width() - 7., if full { 180. } else { 43. }),
                        Sense::hover(),
                    );
                    let p = ui.painter();
                    for y in [r.top(), r.center().y, r.bottom()] {
                        p.hline(r.x_range(), y, Stroke::new(1., EDGE));
                    }
                    let count = if full { 60 } else { 24 };
                    let mut prev = None;
                    for (n, sample) in self.metrics.iter().rev().take(count).enumerate() {
                        let Some(value) = metric(sample) else {
                            prev = None;
                            continue;
                        };
                        let point = pos2(
                            r.right() - n as f32 * r.width() / (count - 1) as f32,
                            r.bottom() - r.height() * value.clamp(0., 100.) / 100.,
                        );
                        if n == 0 {
                            p.circle_filled(point, 3., color);
                        }
                        if let Some(last) = prev {
                            p.line_segment([last, point], Stroke::new(2., color));
                        }
                        prev = Some(point);
                    }
                }
            });
            if full {
                let ram = self
                    .metrics
                    .back()
                    .and_then(|s| s.memory_gb)
                    .map(|v| format!("   ·   {v:.1} GiB RAM"))
                    .unwrap_or_default();
                ui.label(small(format!(
                    "System-wide utilization from 0 to 100%{ram}. Samples stay in memory."
                )));
            }
        });
    }
    fn week(&self, ui: &mut Ui) {
        let today = Local::now().date_naive();
        let mut days = [0u64; 7];
        for s in self.history.iter().cloned().chain(self.engine.active()) {
            if let Some(t) = chrono::DateTime::from_timestamp(s.started_at, 0) {
                let age = (today - t.with_timezone(&Local).date_naive()).num_days();
                if (0..7).contains(&age) {
                    days[6 - age as usize] += s.duration_secs;
                }
            }
        }
        card().show(ui, |ui| {
            ui.set_min_size(vec2(ui.available_width(), 157.));
            ui.horizontal(|ui| {
                ui.label(title("Last 7 days", 16.));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(title(short(days.iter().sum()), 18.).color(LIME));
                });
            });
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 105.), Sense::hover());
            let max = *days.iter().max().unwrap_or(&1).max(&1) as f32;
            for (i, s) in days.iter().enumerate() {
                let date = today - chrono::Days::new(6 - i as u64);
                let x = r.left() + r.width() * (i as f32 + 0.5) / 7.;
                let bottom = r.bottom() - 25.;
                let bg = Rect::from_center_size(pos2(x, bottom - 38.), vec2(r.width() / 13., 76.));
                ui.painter().rect_filled(bg, 5., RAISED);
                if *s > 0 {
                    let mut bar = bg;
                    bar.min.y = bottom - (76. * (*s as f32) / max).max(4.);
                    ui.painter()
                        .rect_filled(bar, 5., if i == 6 { LIME } else { LILAC });
                }
                ui.interact(bg, ui.scope_id().with(i), Sense::hover())
                    .on_hover_text(format!("{date}   {}", clock(*s)));
                ui.painter().text(
                    pos2(x, r.bottom()),
                    Align2::CENTER_BOTTOM,
                    date.weekday().to_string(),
                    FontId::proportional(12.),
                    if i == 6 { WHITE } else { MUTED },
                );
            }
        });
    }
}
