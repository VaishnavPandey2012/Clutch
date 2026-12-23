use super::*;
use clutch_core::{Corner, Hud};

struct Reading {
    name: &'static str,
    value: String,
    color: Color32,
    chars: usize,
}

fn readings(hud: &Hud, sample: Option<&Snapshot>) -> Vec<Reading> {
    let mut rows = Vec::new();
    if hud.cpu {
        rows.push(Reading {
            name: "CPU",
            value: pct(sample.and_then(|m| m.cpu)),
            color: LIME,
            chars: 9,
        });
    }
    if hud.ram {
        rows.push(Reading {
            name: "RAM",
            value: pct(sample.and_then(|m| m.ram)),
            color: LILAC,
            chars: 9,
        });
    }
    if hud.used {
        let used = sample.and_then(|m| Some(m.memory_gb? * m.ram? / 100.));
        rows.push(Reading {
            name: "RAM",
            value: used.map_or_else(|| "—".into(), |n| format!("{n:.1} GiB")),
            color: LILAC,
            chars: 16,
        });
    }
    if hud.clock {
        let freq = sample.and_then(|m| m.clock_mhz);
        rows.push(Reading {
            name: "CPU",
            value: freq.map_or_else(|| "—".into(), |n| format!("{:.2} GHz", n as f32 / 1000.)),
            color: LIME,
            chars: 14,
        });
    }
    rows
}

fn anchor(corner: Corner, monitor: Vec2, size: Vec2) -> Pos2 {
    let right = matches!(corner, Corner::TopRight | Corner::BottomRight);
    let bottom = matches!(corner, Corner::BottomLeft | Corner::BottomRight);
    pos2(
        if right {
            (monitor.x - size.x - 18.).max(0.)
        } else {
            18.
        },
        if bottom {
            (monitor.y - size.y - 48.).max(0.)
        } else {
            36.
        },
    )
}

fn dimensions(hud: &Hud, rows: &[Reading]) -> Vec2 {
    let chars = rows.iter().map(|r| r.chars);
    let width = if hud.stacked {
        chars.max().unwrap_or_default()
    } else {
        chars.sum()
    };
    let count = if hud.stacked { rows.len() } else { 1 };
    vec2(
        (width as f32 * hud.size as f32 * 0.62 + 16.).ceil(),
        count as f32 * (hud.size as f32 + 8.) + 8.,
    )
}

fn paint(ui: &Ui, rect: Rect, hud: &Hud, rows: &[Reading]) {
    let painter = ui.painter();
    let size = hud.size as f32;
    painter.rect_filled(
        rect,
        8.,
        Color32::from_rgba_unmultiplied(9, 11, 16, (hud.opacity * 255.) as u8),
    );
    let mut at = rect.min + vec2(10., 8.);
    for reading in rows {
        for (pos, text, color) in [
            (at, reading.name, reading.color),
            (at + vec2(2.4 * size, 0.), reading.value.as_str(), WHITE),
        ] {
            // Keep labels legible on bright games with the background turned off.
            painter.text(
                pos + vec2(1., 1.),
                Align2::LEFT_TOP,
                text,
                FontId::monospace(size),
                Color32::BLACK,
            );
            painter.text(pos, Align2::LEFT_TOP, text, FontId::monospace(size), color);
        }
        if hud.stacked {
            at.y += size + 8.;
        } else {
            at.x += reading.chars as f32 * 0.62 * size;
        }
    }
}

impl App {
    pub fn hud_settings(&mut self, ui: &mut Ui, hud: &mut Hud) {
        ui.label(small("Minimize Clutch and keep only these readings on top. Clicks pass through to your game."));
        ui.horizontal_wrapped(|ui| {
            let before = hud.clone();
            ui.checkbox(&mut hud.cpu, "CPU %");
            ui.checkbox(&mut hud.ram, "RAM %");
            ui.checkbox(&mut hud.used, "RAM used");
            ui.checkbox(&mut hud.clock, "CPU clock");
            if !hud.has_metrics() {
                *hud = before;
                self.notify("Keep at least one reading selected.");
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (corner, label) in [
                (Corner::TopLeft, "Top left"),
                (Corner::TopRight, "Top right"),
                (Corner::BottomLeft, "Bottom left"),
                (Corner::BottomRight, "Bottom right"),
            ] {
                ui.selectable_value(&mut hud.corner, corner, label);
            }
            ui.checkbox(&mut hud.stacked, "Stack vertically");
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(Slider::new(&mut hud.size, 12..=24).text("Text size"));
            ui.add(
                Slider::new(&mut hud.opacity, 0.0..=1.)
                    .fixed_decimals(2)
                    .text("Background"),
            );
        });
        let rows = readings(hud, self.metrics.back());
        let (rect, _) = ui.allocate_exact_size(dimensions(hud, &rows), Sense::hover());
        paint(ui, rect, hud, &rows);
        if hud.clock {
            ui.label(small(
                "Clock speed is system-reported. A dash means no reading is available.",
            ));
        }
        ui.horizontal_wrapped(|ui| {
            let active = self.overlay == Overlay::Hud;
            if button(
                ui,
                if active {
                    "Exit Hide Mode"
                } else {
                    "Start Hide Mode"
                },
                true,
            ) {
                self.toggle(Overlay::Hud);
            }
            if button(ui, "Reset layout", false) {
                *hud = Hud::default();
            }
            let key = &self.engine.config().shortcuts[3];
            if !key.is_empty() && self.conflicts.is_empty() {
                ui.label(small(format!("Toggle with {key}")));
            } else {
                ui.label(small("Restore Clutch from the taskbar or Dock to exit."));
            }
        });
    }

    pub fn draw_hud(&mut self, ctx: &Context) {
        let hud = &self.engine.config().hud;
        let rows = readings(hud, self.metrics.back());
        let size = dimensions(hud, &rows);
        let monitor = ctx
            .input(|i| i.viewport().monitor_size)
            .unwrap_or(vec2(1024., 768.));
        let window = ViewportBuilder::default()
            .with_title("Clutch performance")
            .with_window_type(X11WindowType::Notification)
            .with_inner_size(size)
            .with_position(anchor(hud.corner, monitor, size))
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_taskbar(false)
            .with_always_on_top()
            .with_active(false)
            .with_mouse_passthrough(true);
        ctx.show_viewport_immediate(ViewportId::from_hash_of("performance"), window, |ui, _| {
            if ui.input(|i| i.viewport().close_requested()) {
                self.overlay = Overlay::Hidden;
            }
            paint(ui, ui.max_rect(), hud, &rows);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_selected_counters_appear_and_missing_values_are_explicit() {
        let hud = Hud {
            cpu: false,
            ram: false,
            used: true,
            clock: true,
            ..Hud::default()
        };
        let data = Snapshot {
            memory_gb: Some(16.),
            ram: Some(25.),
            ..Snapshot::default()
        };
        let rows = readings(&hud, Some(&data));
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].value, "4.0 GiB");
        assert_eq!(rows[1].value, "—");
    }
    #[test]
    fn every_corner_fits_at_max_size_and_layout_does_not_jump() {
        let screen = vec2(1024., 768.);
        for stacked in [true, false] {
            let hud = Hud {
                stacked,
                clock: true,
                used: true,
                size: 24,
                ..Hud::default()
            };
            let data = Snapshot {
                cpu: Some(100.),
                ram: Some(100.),
                memory_gb: Some(128.),
                clock_mhz: Some(5600),
                ..Snapshot::default()
            };
            let size = dimensions(&hud, &readings(&hud, None));
            assert_eq!(size, dimensions(&hud, &readings(&hud, Some(&data))));
            for corner in [
                Corner::TopLeft,
                Corner::TopRight,
                Corner::BottomLeft,
                Corner::BottomRight,
            ] {
                let rect = Rect::from_min_size(anchor(corner, screen, size), size);
                assert!(Rect::from_min_size(Pos2::ZERO, screen).contains_rect(rect));
            }
        }
    }
}
