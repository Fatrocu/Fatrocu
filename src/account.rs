use crate::tr;
use eframe::egui;
use fatrocu_core::chatgpt::{self, Session};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

#[derive(Default)]
pub struct Account {
    pub session: Option<Arc<Session>>,
    pub selected: usize,
    waiting: Option<mpsc::Receiver<Result<Session, String>>>,
    stop: Arc<AtomicBool>,
    error: String,
    welcome: bool,
}
impl Account {
    pub fn poll(&mut self) {
        if let Some(rx) = &self.waiting {
            match rx.try_recv() {
                Ok(Ok(s)) => {
                    self.welcome = s.first;
                    self.session = Some(Arc::new(s));
                    self.selected = 0;
                }
                Ok(Err(e)) => self.error = e,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => self.error = "Sign-in stopped".into(),
            }
            self.waiting = None;
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui, root: &Path) {
        if let Some(s) = &self.session {
            egui::ComboBox::from_id_salt("openai-model")
                .selected_text(&s.models[self.selected].1)
                .show_ui(ui, |ui| {
                    for (i, (_, label)) in s.models.iter().enumerate() {
                        ui.selectable_value(&mut self.selected, i, label);
                    }
                });
            ui.hyperlink_to(tr("Manage usage"), "https://chatgpt.com/settings/usage");
            if ui.button(tr("Sign out")).clicked() {
                self.session = None;
            }
        } else if self.waiting.is_some() {
            ui.spinner();
            ui.label(tr("Finish in your browser"));
            if ui.button(tr("Cancel")).clicked() {
                self.stop.store(true, Ordering::Relaxed);
                self.waiting = None;
            }
        } else {
            let returning = root.join("chatgpt-registration.sqlite3").is_file();
            let sign_in = ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(tr("Continue with ChatGPT"))
                            .color(egui::Color32::BLACK),
                    )
                    .fill(egui::Color32::WHITE)
                    .corner_radius(18),
                )
                .clicked();
            let new = returning && ui.small_button(tr("Other account")).clicked();
            if sign_in || new {
                let (tx, rx) = mpsc::channel();
                self.waiting = Some(rx);
                self.error.clear();
                let root = root.to_owned();
                let ctx = ui.ctx().clone();
                self.stop = Arc::new(AtomicBool::new(false));
                let stop = self.stop.clone();
                std::thread::spawn(move || {
                    let res = chatgpt::login(&root, new, &stop, |url| {
                        webbrowser::open(url)?;
                        Ok(())
                    });
                    let _ = tx.send(res.map_err(|e| e.to_string()));
                    ctx.request_repaint();
                });
            }
            if !self.error.is_empty() {
                ui.colored_label(ui.visuals().warn_fg_color, tr(&self.error));
            }
        }
        if self.welcome {
            egui::Modal::new(egui::Id::unique("chatgpt-welcome")).show(ui.ctx(), |ui| {
                ui.set_max_width(390.);
                ui.heading("ChatGPT");
                ui.label(tr(
                    "Eligible requests use your ChatGPT plan. Manage usage in ChatGPT settings.",
                ));
                if ui.button(tr("Continue")).clicked() {
                    self.welcome = false;
                }
            });
        }
    }
}
