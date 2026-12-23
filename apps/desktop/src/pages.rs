use super::*;

fn section(ui: &mut Ui, heading: &str, body: impl FnOnce(&mut Ui)) {
    card().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.;
        ui.label(title(heading, 18.));
        body(ui);
    });
}

impl App {
    pub fn library(&mut self, ui: &mut Ui) {
        let mut cfg = self.engine.config().clone();
        section(ui, "Game detection", |ui| {
            ui.checkbox(&mut cfg.detection, "Detect running games on this device");
            ui.label(small("Clutch matches executable names locally. Add the game process itself, including .exe on Windows."));
            if let Some(error) = self.metrics.back().and_then(|s| s.detection_error.as_ref()) {
                ui.colored_label(AMBER, error);
            }
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.game)
                        .hint_text("Game name")
                        .char_limit(64)
                        .desired_width(190.),
                );
                ui.add(
                    TextEdit::singleline(&mut self.exe)
                        .hint_text("game.exe")
                        .char_limit(128)
                        .desired_width(200.),
                );
                if button(ui, format!("{}  Add game", ic::PLUS), true) {
                    let name = self.game.trim();
                    let exe = self.exe.trim();
                    if name.is_empty() || exe.is_empty() || exe.contains(['/', '\\']) {
                        self.error = Some(
                            "Enter a display name and an executable filename without its path."
                                .into(),
                        );
                    } else if cfg
                        .games
                        .iter()
                        .chain(clutch_platform::catalog().iter())
                        .any(|(n, e)| n.eq_ignore_ascii_case(name) || e.eq_ignore_ascii_case(exe))
                    {
                        self.error = Some("This game or executable is already listed.".into());
                    } else {
                        cfg.games.push((name.into(), exe.into()));
                        self.game.clear();
                        self.exe.clear();
                    }
                }
            });
        });
        section(ui, "Game library", |ui| {
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text("Search games or executables")
                    .desired_width(305.),
            );
            ui.label(small(
                "These are detection rules. Start a timer manually or opt into Lock In for a game.",
            ));
            let query = self.search.trim().to_lowercase();
            let custom = cfg.games.len();
            let mut count = 0;
            for (i, (name, exe)) in cfg
                .games
                .clone()
                .into_iter()
                .chain(clutch_platform::catalog())
                .enumerate()
            {
                if !format!("{name} {exe}").to_lowercase().contains(&query) {
                    continue;
                }
                count += 1;
                ui.separator();
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width((ui.available_width() - 335.).max(150.));
                            ui.add(Label::new(title(&name, 15.)).truncate())
                                .on_hover_text(&name);
                            ui.add(Label::new(small(&exe)).truncate())
                                .on_hover_text(&exe);
                        });
                        let mut auto = cfg.auto_lock.contains(&name);
                        if ui.checkbox(&mut auto, "Auto Lock In").changed() {
                            cfg.auto_lock.retain(|n| n != &name);
                            if auto {
                                cfg.auto_lock.push(name.clone());
                            }
                        }
                        ui.add_enabled_ui(self.engine.active().is_none(), |ui| {
                            if ui.button("Start").clicked() {
                                self.event(Event::Start(name.clone()));
                                self.page = Page::Overview;
                            }
                        });
                        if i < custom && ui.button("Remove").clicked() {
                            cfg.games.retain(|(n, _)| n != &name);
                            cfg.auto_lock.retain(|n| n != &name);
                        }
                    });
                });
            }
            if count == 0 {
                ui.label(small("No matching games."));
            }
        });
        if cfg != *self.engine.config() {
            self.save(cfg);
        }
    }

    pub fn sessions(&mut self, ui: &mut Ui) {
        section(ui, "All-time activity", |ui| {
            ui.columns(3, |cols| {
                for (i, (name, value)) in [
                    ("Sessions", self.history.len().to_string()),
                    (
                        "Playtime",
                        short(self.history.iter().map(|s| s.duration_secs).sum()),
                    ),
                    (
                        "Lock In",
                        short(self.history.iter().map(|s| s.focus_secs).sum()),
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    cols[i].label(small(name));
                    cols[i].label(title(value, 26.));
                }
            });
        });
        if let Some(s) = self.engine.active() {
            section(ui, "Current session", |ui| {
                ui.label(format!(
                    "{}    {}    Focus   {}",
                    s.game,
                    clock(s.duration_secs),
                    clock(s.focus_secs)
                ));
                if button(ui, "End session", false) {
                    self.event(Event::Stop);
                }
            });
        }
        section(ui, "Session history", |ui| {
            if self.history.is_empty() {
                ui.label(small("Completed sessions will appear here."));
            }
            for s in &self.history {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width() - 225.);
                        ui.add(Label::new(title(&s.game, 16.)).truncate());
                        let source = if s.recovered {
                            "Recovered"
                        } else if s.manual {
                            "Manual"
                        } else {
                            "Detected"
                        };
                        ui.label(small(format!("{}   ·   {source}", time(s.started_at))));
                    });
                    ui.label(RichText::new(clock(s.duration_secs)).monospace().size(16.));
                    if ui.button("Recap").clicked() {
                        self.dialog = Some(Dialog::Recap(s.clone()));
                    }
                });
            }
        });
    }

    pub fn settings(&mut self, ui: &mut Ui) {
        let mut cfg = self.engine.config().clone();
        section(ui, "Lock In", |ui| {
            ui.label(small("Track focus time and hide media widgets and tips. Your other apps and system settings stay unchanged."));
            ui.horizontal(|ui| {
                ui.label("Focus timer");
                ui.add(
                    DragValue::new(&mut cfg.focus_minutes)
                        .range(0..=720)
                        .suffix(" min"),
                );
                ui.label(small(
                    "0 keeps Lock In on until you stop it or the session ends.",
                ));
            });
            if ui.link("Configure automatic Lock In by game").clicked() {
                self.page = Page::Library;
            }
        });
        section(ui, "Hide Mode", |ui| self.hud_settings(ui, &mut cfg.hud));
        section(ui, "Widgets", |ui| {
            ui.checkbox(&mut cfg.show_metrics, "Show system load");
            ui.checkbox(&mut cfg.show_media, "Show media controls");
            ui.checkbox(&mut cfg.suggestions, "Show dashboard tips");
            ui.horizontal(|ui| {
                ui.label("Overlay opacity");
                ui.add(Slider::new(&mut cfg.opacity, 0.5..=1.).fixed_decimals(2));
            });
        });
        section(ui, "Global shortcuts", |ui| {
            ui.label(small(
                "Enter a combination such as Ctrl+Shift+Space. Leave a field blank to disable it.",
            ));
            Grid::new("bindings").spacing([20., 8.]).show(ui, |ui| {
                for (label, key) in [
                    "Interactive overlay",
                    "Lock In",
                    "Play or pause",
                    "Hide Mode",
                ]
                .iter()
                .zip(&mut self.bindings)
                {
                    ui.label(*label);
                    ui.add(TextEdit::singleline(key).char_limit(48));
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                if button(ui, "Apply shortcuts", true) {
                    cfg.shortcuts = self.bindings.iter().map(|s| s.trim().to_owned()).collect();
                }
                if button(ui, "Restore defaults", false) {
                    self.bindings = Config::default().shortcuts;
                    cfg.shortcuts = self.bindings.clone();
                }
            });
            for issue in &self.conflicts {
                ui.colored_label(AMBER, issue);
            }
        });
        section(ui, "Privacy and storage", |ui| {
            ui.checkbox(&mut cfg.detection, "Detect running games locally");
            ui.label(small("Completed sessions stay here until deleted. No accounts, telemetry, screenshots or uploads."));
            ui.label(small(self.directory.display().to_string()));
            ui.horizontal(|ui| {
                if button(ui, "Export JSON", false) {
                    let path = self.directory.join(format!(
                        "sessions-{}.json",
                        Local::now().format("%Y%m%d-%H%M%S")
                    ));
                    match self.engine.export(&path) {
                        Ok(()) => self.notify(format!("Saved {}", path.display())),
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
                if button(ui, "Clear history", false) {
                    self.dialog = Some(Dialog::Clear);
                }
            });
        });
        if cfg != *self.engine.config() {
            self.save(cfg);
        }
    }

    pub fn dialogs(&mut self, ctx: &Context) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        let mut close = false;
        let modal = Modal::new(Id::unique("session")).frame(card()).show(ctx,|ui| {
            ui.set_width(365.);
            match &dialog {
                Dialog::Start => {
                    ui.label(title("Start a session",22.));
                    ui.label(small("Manual tracking continues until you end the session."));
                    let input = ui.add(TextEdit::singleline(&mut self.manual).hint_text("Game name").char_limit(64).desired_width(365.));
                    if input.gained_focus() || !ctx.memory(|m|m.focused().is_some()) { input.request_focus(); }
                    let name = self.manual.trim();
                    let enter = ui.input(|i| i.key_pressed(Key::Enter));
                    if ui.add_enabled_ui(!name.is_empty(),|ui| button(ui,"Start tracking",true)).inner || (enter && !name.is_empty()) {
                        self.event(Event::Start(name.to_owned()));
                        self.manual.clear();
                        close=true;
                    }
                }
                Dialog::Clear => {
                    ui.label(title("Delete session history?",20.));
                    ui.label("This permanently removes completed sessions from Clutch. Current tracking and exports are preserved.");
                    if button(ui,"Delete completed sessions",false) {
                        match self.engine.clear_history() {
                            Ok(()) => self.reload(),
                            Err(err) => self.error=Some(err.to_string()),
                        }
                        close=true;
                    }
                }
                Dialog::Recap(s) => {
                    ui.label(title("SESSION COMPLETE",13.).color(LIME));
                    ui.label(title(&s.game,25.));
                    ui.label(small(time(s.started_at)));
                    ui.label(format!("Playtime    {}      Focus    {}",clock(s.duration_secs),clock(s.focus_secs)));
                    if s.recovered { ui.colored_label(AMBER,"Recovered through the last saved checkpoint."); }
                }
            }
            if ui.button("Close").clicked() { close=true; }
        });
        if !close && !modal.should_close() {
            self.dialog = Some(dialog);
        }
    }

    pub fn draw_overlay(&mut self, ctx: &Context) {
        if self.overlay == Overlay::Hud {
            if !self.hud_visible && ctx.input(|i| i.viewport().minimized != Some(true)) {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
            self.hud_visible = true;
            self.draw_hud(ctx);
            return;
        }
        self.hud_visible = false;
        if self.overlay == Overlay::Hidden {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.overlay = Overlay::Hidden;
            return;
        }
        let cfg = self.engine.config();
        let media = cfg.show_media && !self.engine.locked();
        let metrics = cfg.show_metrics;
        let height = 130. + if metrics { 32. } else { 0. } + if media { 55. } else { 0. };
        let fill = Color32::from_rgba_unmultiplied(21, 24, 32, (255. * cfg.opacity) as u8);
        let window = ViewportBuilder::default()
            .with_title("Clutch overlay")
            .with_inner_size([354., height])
            .with_resizable(false)
            .with_position([24., 48.])
            .with_transparent(true)
            .with_decorations(false)
            .with_always_on_top()
            .with_active(true)
            .with_taskbar(false);
        ctx.show_viewport_immediate(ViewportId::from_hash_of("interactive"), window, |ui, _| {
            if ui.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape)) {
                self.overlay = Overlay::Hidden;
                return;
            }
            let r = ui.max_rect();
            ui.painter().rect_filled(r, 14., fill);
            area(ui, r.shrink2(vec2(16., 10.)), "controls", |ui| {
                ui.spacing_mut().item_spacing.y = 6.;
                ui.horizontal(|ui| {
                    ui.label(title("CLUTCH", 14.).color(LIME));
                    if self.engine.locked() {
                        ui.label(small(format!("Focus  {}", clock(self.engine.focus_secs()))));
                    }
                    {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button(ic::X).on_hover_text("Close overlay").clicked() {
                                self.overlay = Overlay::Hidden;
                            }
                            if ui
                                .button(ic::PUSH_PIN)
                                .on_hover_text("Hide Mode · performance only")
                                .clicked()
                            {
                                self.overlay = Overlay::Hud;
                            }
                        });
                    }
                });
                let active = self.engine.active();
                ui.horizontal(|ui| {
                    ui.label(title(
                        clock(active.as_ref().map_or(0, |s| s.duration_secs)),
                        17.,
                    ));
                    ui.add(
                        Label::new(
                            active
                                .as_ref()
                                .map_or("No game running", |s| s.game.as_str()),
                        )
                        .truncate(),
                    );
                });
                if metrics {
                    let last = self.metrics.back();
                    ui.label(small(format!(
                        "CPU   {}      RAM   {}",
                        pct(last.and_then(|m| m.cpu)),
                        pct(last.and_then(|m| m.ram))
                    )));
                }
                {
                    ui.horizontal(|ui| {
                        self.lock_button(ui);
                        let drag = ui.add(
                            Label::new(small(format!("{}  Drag", ic::ARROWS_OUT_CARDINAL)))
                                .sense(Sense::drag()),
                        );
                        if drag.drag_started() {
                            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
                        }
                    });
                    if media {
                        ui.horizontal(|ui| self.controls(ui));
                    }
                }
            });
        });
    }
}
