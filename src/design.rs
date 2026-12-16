use crate::{App, Page, language, tr};
use eframe::egui::{self, Color32, FontId, RichText, Stroke, TextStyle, vec2};

const MINT: Color32 = Color32::from_rgb(117, 239, 176);
const INK: Color32 = Color32::from_rgb(16, 20, 23);
const SURFACE: Color32 = Color32::from_rgb(25, 31, 35);

pub fn setup(ctx: &egui::Context) -> egui::TextureHandle {
    ctx.set_theme(egui::Theme::Dark);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = vec2(10., 8.);
        style.spacing.button_padding = vec2(12., 6.);
        style.spacing.interact_size.y = 28.;
        style.spacing.combo_width = 180.;
        for (key, size) in [
            (TextStyle::Heading, 21.),
            (TextStyle::Body, 15.),
            (TextStyle::Button, 15.),
            (TextStyle::Small, 13.),
        ] {
            style.text_styles.insert(key, FontId::proportional(size));
        }
        let v = &mut style.visuals;
        v.panel_fill = INK;
        v.window_fill = SURFACE;
        v.faint_bg_color = SURFACE;
        v.extreme_bg_color = Color32::from_rgb(10, 14, 16);
        v.selection.bg_fill = Color32::from_rgb(30, 79, 63);
        v.selection.stroke = Stroke::new(1., MINT);
        v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(202, 211, 213);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1., Color32::from_rgb(46, 55, 60));
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(42, 51, 56);
        v.widgets.inactive.fg_stroke.color = Color32::from_rgb(224, 230, 232);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(49, 68, 65);
        v.widgets.hovered.bg_stroke = Stroke::new(1., MINT);
        for w in [
            &mut v.widgets.active,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
        ] {
            w.corner_radius = 7.into();
        }
    });
    let img = image::load_from_memory(include_bytes!("mark.png"))
        .unwrap()
        .to_rgba8();
    ctx.load_texture(
        "brand",
        egui::ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            &img,
        ),
        Default::default(),
    )
}
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE)
        .corner_radius(14)
        .inner_margin(16)
}
pub fn primary(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).strong().color(INK))
        .fill(MINT)
        .min_size(vec2(132., 36.))
}

impl App {
    pub fn navigation(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("navigation")
            .frame(egui::Frame::new().fill(SURFACE).inner_margin(14))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.image((self.logo.id(), vec2(29., 29.)));
                    ui.label(
                        RichText::new("Fatrocu")
                            .size(22.)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.add_space(20.);
                    for (p, name) in [
                        (Page::Dashboard, "Documents"),
                        (Page::Review, "Review queue"),
                        (Page::Reconcile, "Reconciliation"),
                        (Page::Agent, "Assistant"),
                        (Page::Approved, "Approved"),
                        (Page::Settings, "Settings"),
                    ] {
                        let selected = self.page == p;
                        if ui
                            .add(egui::Button::selectable(
                                selected,
                                RichText::new(tr(name)).color(if selected {
                                    MINT
                                } else {
                                    Color32::LIGHT_GRAY
                                }),
                            ))
                            .clicked()
                        {
                            self.page = p;
                        }
                    }
                    if self.busy {
                        ui.spinner();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (label, turkish) in [("EN", false), ("TR", true)] {
                            if ui
                                .selectable_label(language::turkish() == turkish, label)
                                .on_hover_text(if turkish { "Türkçe" } else { "English" })
                                .clicked()
                                && language::save(&self.root, turkish).is_err()
                            {
                                self.error = "Language preference could not be saved.".into();
                            }
                        }
                    });
                });
            });
    }
}
