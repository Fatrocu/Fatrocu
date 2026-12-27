use crate::language::tr;
use eframe::egui;

pub fn reading_status(ui: &mut egui::Ui, review: &ocr::Review) {
    if let Some(kind) = review.detected_kind {
        ui.label(format!(
            "{} · {}",
            tr("Detected type"),
            crate::language::kind(kind)
        ));
    }
    if let Some(warning) = &review.image_warning {
        ui.colored_label(ui.visuals().warn_fg_color, if crate::language::turkish() {"Görüntü kalitesi düşük. Elle kontrol et veya yeniden çek. Taslak alanları boş bırakıldı."}else{warning});
    }
    match review.second_pass.as_str() {
        "failed" => {
            ui.colored_label(ui.visuals().warn_fg_color,tr("Second read failed. Check the local OCR installation. Only Tesseract results are available."));
        }
        "not_configured" => {
            ui.small(tr("Tesseract only · RapidOCR is not configured."));
        }
        "rapidocr" => {
            ui.small(local_format!(
                "RapidOCR checked {} regions",
                "RapidOCR {} bölgeyi kontrol etti",
                review.regions
            ));
        }
        "not_needed" => {
            ui.small(tr("No regions selected for a second read."));
        }
        _ => {}
    }
    for conflict in &review.conflicts {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            local_format!(
                "{} · line {} · Tesseract {} / RapidOCR {}. Check the original.",
                "{} · satır {} · Tesseract {} / RapidOCR {}. Aslını kontrol et.",
                conflict.field.replace('_', " "),
                conflict.line,
                conflict.first,
                conflict.second
            ),
        );
    }
}

use fatrocu_core::{inbox::Entry, ocr, storage::Store};
use std::{path::PathBuf, sync::mpsc, time::Duration};
type Update = Result<(PathBuf, Vec<Entry>), String>;

struct Reading {
    path: PathBuf,
    hash: String,
    rx: mpsc::Receiver<Result<ocr::Preview, String>>,
    result: Option<Result<ocr::Preview, String>>,
}
impl Reading {
    fn start(ctx: egui::Context, path: PathBuf, hash: String, page: u32) -> Self {
        let (tx, rx) = mpsc::channel();
        let input = path.clone();
        let expected = hash.clone();
        std::thread::spawn(move || {
            let text = ocr::read_page(&input, page, Some(&expected))
                .map_err(|e| crate::language::document_error(&e));
            let _ = tx.send(text);
            ctx.request_repaint();
        });
        Self {
            path,
            hash,
            rx,
            result: None,
        }
    }
    fn show(&mut self, ui: &mut egui::Ui) -> bool {
        if self.result.is_none() {
            match self.rx.try_recv() {
                Ok(r) => self.result = Some(r),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.result = Some(Err("Reader stopped".into()))
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    ui.label(tr("Reading locally…"));
                    return false;
                }
            }
        }
        let mut close = false;
        let mut next = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong(self.path.file_name().unwrap_or_default().to_string_lossy());
            if ui.button(tr("Close text")).clicked() {
                close = true;
            }
        });
        match &self.result {
            Some(Ok(result)) => {
                ui.horizontal(|ui| {
                    ui.label(if result.method == "pdf_text" {
                        tr("PDF text layer")
                    } else if result.deskewed {
                        tr("Turkish OCR · straightened")
                    } else {
                        tr("Turkish OCR")
                    });
                    if let Some(q) = result.quality {
                        ui.label(format!("{} / 100 · {}", q.score, tr(q.hint)));
                    }
                    if result.pages > 1 {
                        if result.page > 1 && ui.button(tr("Previous")).clicked() {
                            next = Some(result.page - 1)
                        }
                        ui.label(format!("{} / {}", result.page, result.pages));
                        if result.page < result.pages && ui.button(tr("Next")).clicked() {
                            next = Some(result.page + 1)
                        }
                    }
                });
                ui.small(tr(
                    "Check against the original. Nothing here is saved or approved.",
                ));
                egui::ScrollArea::vertical()
                    .max_height(220.)
                    .id_salt((&self.hash, result.page))
                    .show(ui, |ui| {
                        reading_status(ui, &result.review);
                        for candidate in &result.review.candidates {
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(match candidate.field.as_str() {
                                    "document_number" => tr("Document no."),
                                    "date" => tr("Date"),
                                    "gross_total" => tr("Total"),
                                    "net_total" => "Net",
                                    "tax_total" => tr("VAT"),
                                    field => field,
                                });
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&candidate.value).monospace(),
                                    )
                                    .selectable(true),
                                );
                                confidence(ui, candidate);
                                ui.small(local_format!(
                                    "Line {} · {}",
                                    "Satır {} · {}",
                                    candidate.line,
                                    candidate.evidence
                                ));
                            });
                        }
                        if !result.review.candidates.is_empty() {
                            ui.separator();
                        }
                        if result.text.is_empty() {
                            ui.label(tr("No text detected."));
                        } else {
                            ui.add(
                                egui::Label::new(egui::RichText::new(&result.text).monospace())
                                    .wrap()
                                    .selectable(true),
                            );
                        }
                    });
            }
            Some(Err(err)) => {
                ui.label(tr(err));
            }
            None => {}
        }
        if let Some(page) = next {
            *self = Self::start(ui.ctx().clone(), self.path.clone(), self.hash.clone(), page);
        }
        close
    }
}
pub struct Inbox {
    reading: Option<Reading>,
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
            reading: None,
            result: None,
        }
    }
    pub fn show(
        slot: &mut Option<Self>,
        ui: &mut egui::Ui,
        root: &std::path::Path,
        profile: &str,
    ) -> Option<(PathBuf, Option<String>)> {
        let mut import = None;
        if slot.as_ref().is_some_and(|s| s.profile != profile) {
            *slot = None
        }
        ui.heading(tr("Inbox"));
        if slot.is_none() {
            if ui
                .add_enabled(
                    !profile.is_empty(),
                    egui::Button::new(tr("Watch local folder")),
                )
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
        if ui.button(tr("Stop watching")).clicked() {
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
                ui.label(tr("Selecting or scanning folder…"));
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            }
            Some(Err(e)) => {
                ui.label(e);
            }
            Some(Ok((folder, rows))) => {
                ui.label(local_format!(
                    "{} · {} files · checked every 5s",
                    "{} · {} dosya · 5 saniyede bir kontrol edilir",
                    folder.display(),
                    rows.len()
                ));
                ui.small(tr("Seen means scanned before, not posted. Similarity is only a hint. Choose the correct template above before import."));
                if let Some(active) = &mut state.reading
                    && (!rows
                        .iter()
                        .any(|r| r.path == active.path && r.sha256.as_ref() == Some(&active.hash))
                        || active.show(ui))
                {
                    state.reading = None;
                }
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
                                            egui::Button::new(tr("Import")),
                                        )
                                        .clicked()
                                    {
                                        import = Some((row.path.clone(),row.sha256.clone()));
                                    }
                                    ui.strong(
                                        row.path.file_name().unwrap_or_default().to_string_lossy(),
                                    );
                                    if let Some(err) = &row.issue {
                                        ui.label(err);
                                    }
                                    if let Some(q)=row.quality{
                                      ui.label(format!("{}/100 · {}",q.score,tr(q.hint))).on_hover_text(tr("Image quality only. Scores below 85 suggest manual inspection."));
                                    }
                                    if let Some(hash)=&row.sha256 && ocr::supported(&row.path)
                                    && ui.add_enabled(state.reading.as_ref().is_none_or(|v|v.result.is_some()),egui::Button::new(tr("Read text"))).clicked(){
                                      state.reading=Some(Reading::start(ui.ctx().clone(),row.path.clone(),hash.clone(),1));
                                    }
                                    if row.seen_before {
                                        ui.label(tr("Seen"));
                                    }
                                    for (label, other) in [
                                        (tr("Exact copy"), &row.copy_of),
                                        (tr("Possibly similar"), &row.similar_to),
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

pub fn confidence(ui: &mut egui::Ui, item: &ocr::Candidate) {
    if let Some(score) = item.confidence {
        let engine = if item.second_read {
            "RapidOCR"
        } else {
            "Tesseract"
        };
        let label = format!("{engine} {score}/100");
        let response = if score < 85 {
            ui.colored_label(ui.visuals().warn_fg_color, label)
        } else {
            ui.small(label)
        };
        response.on_hover_text(tr("Recognition score for the original suggestion. It does not verify the field or any edits."));
    } else {
        ui.small(tr("Unscored"));
    }
}
