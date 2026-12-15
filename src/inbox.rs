use eframe::egui;
use fatrocu_core::{inbox::Entry, storage::Store};
use std::{path::PathBuf, sync::mpsc, time::Duration};
type Update = Result<(PathBuf, Vec<Entry>), String>;

pub struct Inbox {
    profile: String,
    rx: mpsc::Receiver<Update>,
    _stop: mpsc::Sender<()>,
    result: Option<Update>,
}
impl Inbox {
    fn start(ctx: egui::Context, root: PathBuf, profile: String) -> Self {
        let (tx, rx) = mpsc::channel();
        let (stop, cancel) = mpsc::channel();
        let id = profile.clone();
        std::thread::spawn(move || {
            let Some(folder) = rfd::FileDialog::new().pick_folder() else {
                ctx.request_repaint();
                return;
            };
            let run = || -> anyhow::Result<()> {
                let mut store = Store::open(root)?;
                let mut previous = None;
                let mut scan = fatrocu_core::inbox::FolderScan::default();
                loop {
                    if cancel.try_recv() != Err(mpsc::TryRecvError::Empty) {
                        break;
                    }
                    let mut stamp = Vec::new();
                    for entry in std::fs::read_dir(&folder)? {
                        let e = entry?;
                        if e.file_type()?.is_file() {
                            let m = e.metadata()?;
                            stamp.push((e.file_name(), m.len(), m.modified()?));
                        }
                    }
                    stamp.sort();
                    if previous.as_ref() != Some(&stamp) {
                        let rows = scan.refresh(&mut store, &id, &folder)?;
                        if tx.send(Ok((folder.clone(), rows))).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                        previous = Some(stamp);
                    }
                    if !matches!(
                        cancel.recv_timeout(Duration::from_secs(5)),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    ) {
                        break;
                    }
                }
                Ok(())
            };
            if let Err(e) = run() {
                let _ = tx.send(Err(format!("{e:#}")));
                ctx.request_repaint();
            }
        });
        Self {
            profile,
            rx,
            _stop: stop,
            result: None,
        }
    }
    pub fn show(
        slot: &mut Option<Self>,
        ui: &mut egui::Ui,
        root: &std::path::Path,
        profile: &str,
    ) -> Option<PathBuf> {
        let mut import = None;
        if slot.as_ref().is_some_and(|s| s.profile != profile) {
            *slot = None
        }
        ui.heading("Inbox");
        if slot.is_none() {
            if ui
                .add_enabled(!profile.is_empty(), egui::Button::new("Watch local folder"))
                .clicked()
            {
                *slot = Some(Self::start(
                    ui.ctx().clone(),
                    root.into(),
                    profile.to_owned(),
                ));
            }
            return None;
        }
        if ui.button("Stop watching").clicked() {
            *slot = None;
            return None;
        }
        let state = slot.as_mut()?;
        loop {
            match state.rx.try_recv() {
                Ok(msg) => state.result = Some(msg),
                Err(mpsc::TryRecvError::Disconnected) if state.result.is_none() => {
                    *slot = None;
                    return None;
                }
                Err(_) => break,
            }
        }
        match &state.result {
            None => {
                ui.label("Selecting or scanning folder…");
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            }
            Some(Err(e)) => {
                ui.label(e);
            }
            Some(Ok((folder, rows))) => {
                ui.label(format!(
                    "{} · {} files · checked every 5s",
                    folder.display(),
                    rows.len()
                ));
                ui.small("Seen means scanned before, not posted. Similarity is only a hint. Choose the correct template above before import.");
                egui::ScrollArea::vertical()
                    .max_height(225.)
                    .id_salt("inbox")
                    .show(ui, |ui| {
                        for row in rows {
                            ui.push_id(&row.path, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .add_enabled(
                                            row.issue.is_none(),
                                            egui::Button::new("Import"),
                                        )
                                        .clicked()
                                    {
                                        import = Some(row.path.clone());
                                    }
                                    ui.strong(
                                        row.path.file_name().unwrap_or_default().to_string_lossy(),
                                    );
                                    if let Some(err) = &row.issue {
                                        ui.label(err);
                                    }
                                    if row.seen_before {
                                        ui.label("Seen");
                                    }
                                    for (label, other) in [
                                        ("Exact copy", &row.copy_of),
                                        ("Possibly similar", &row.similar_to),
                                    ] {
                                        if let Some(path) = other {
                                            ui.label(format!(
                                                "{} · {}",
                                                label,
                                                path.file_name()
                                                    .unwrap_or_default()
                                                    .to_string_lossy()
                                            ));
                                        }
                                    }
                                })
                            });
                        }
                    });
            }
        }
        import
    }
}
