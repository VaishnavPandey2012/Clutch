use super::*;
pub use egui_phosphor::regular as ic;
pub const BG: Color32 = Color32::from_rgb(9, 11, 16);
pub const CARD: Color32 = Color32::from_rgb(21, 24, 32);
pub const RAISED: Color32 = Color32::from_rgb(32, 37, 49);
pub const EDGE: Color32 = Color32::from_rgb(43, 48, 61);
pub const WHITE: Color32 = Color32::from_rgb(245, 247, 250);
pub const MUTED: Color32 = Color32::from_rgb(158, 167, 186);
pub const LIME: Color32 = Color32::from_rgb(163, 246, 53);
pub const LILAC: Color32 = Color32::from_rgb(153, 165, 255);
pub const AMBER: Color32 = Color32::from_rgb(255, 180, 84);

pub fn texture(ctx: &Context, name: &str, bytes: &[u8]) -> Result<TextureHandle> {
    let i = eframe::icon_data::from_png_bytes(bytes)?;
    let img = ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.rgba);
    Ok(ctx.load_texture(name, img, TextureOptions::LINEAR))
}
pub fn configure(ctx: &Context) {
    let mut f = FontDefinitions::default();
    for (name, bytes, family) in [
        (
            "Inter",
            include_bytes!("../../../assets/fonts/Inter-460.ttf").as_slice(),
            FontFamily::Proportional,
        ),
        (
            "Bold",
            include_bytes!("../../../assets/fonts/Inter-720.ttf").as_slice(),
            FontFamily::Name("Bold".into()),
        ),
    ] {
        f.font_data
            .insert(name.into(), FontData::from_static(bytes).into());
        f.families.entry(family).or_default().insert(0, name.into());
    }
    egui_phosphor::add_to_fonts(&mut f, egui_phosphor::Variant::Regular);
    let fallback = f.families[&FontFamily::Proportional].clone();
    f.families
        .get_mut(&FontFamily::Name("Bold".into()))
        .unwrap()
        .extend(fallback);
    ctx.set_fonts(f);
    ctx.set_theme(Theme::Dark);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = vec2(10., 10.);
        s.spacing.button_padding = vec2(14., 9.);
        s.spacing.interact_size.y = 30.;
        s.visuals.window_fill = CARD;
        s.visuals.panel_fill = BG;
        s.visuals.override_text_color = Some(WHITE);
        s.visuals.selection.bg_fill = Color32::from_rgb(57, 82, 33);
        s.visuals.selection.stroke = Stroke::new(2., LIME);
        s.visuals.hyperlink_color = LILAC;
        s.visuals.widgets.active.fg_stroke.color = LIME;
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1., LILAC);
        s.visuals.widgets.inactive.weak_bg_fill = RAISED;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
    });
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Bold".into()))
}
pub fn title(s: impl Into<String>, size: f32) -> RichText {
    RichText::new(s).font(bold(size)).color(WHITE)
}
pub fn small(s: impl Into<String>) -> RichText {
    RichText::new(s).color(MUTED).size(13.)
}
pub fn card() -> Frame {
    Frame::NONE
        .fill(CARD)
        .inner_margin(20)
        .corner_radius(15)
        .stroke(Stroke::new(1., EDGE))
}
pub fn button(ui: &mut Ui, label: impl Into<String>, primary: bool) -> bool {
    let text = title(label, 14.).color(if primary { BG } else { WHITE });
    ui.add(
        Button::new(text)
            .min_size(vec2(0., 38.))
            .corner_radius(9)
            .fill(if primary { LIME } else { RAISED }),
    )
    .clicked()
}
pub fn area(ui: &mut Ui, rect: Rect, id: &'static str, body: impl FnOnce(&mut Ui)) {
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    body(&mut child);
}
pub fn clock(s: u64) -> String {
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
pub fn short(s: u64) -> String {
    match s {
        0 => "0m".into(),
        1..60 => format!("{s}s"),
        60..3600 => format!("{}m", s / 60),
        _ => format!("{}h {}m", s / 3600, s / 60 % 60),
    }
}
pub fn pct(p: Option<f32>) -> String {
    p.map_or_else(|| "—".into(), |v| format!("{v:.0}%"))
}
pub fn time(t: i64) -> String {
    chrono::DateTime::from_timestamp(t, 0)
        .map(|d| {
            d.with_timezone(&Local)
                .format("%b %d, %Y  ·  %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}
