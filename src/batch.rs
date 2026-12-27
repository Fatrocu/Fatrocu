use crate::language::tr;
use crate::worker::Job;
use eframe::egui;
use fatrocu_core::model::Document;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::mpsc,
};

#[derive(Default)]
pub struct Batch {
    pub guard: Option<crate::recovery::Guard>,
    pending: VecDeque<PathBuf>,
    current: Option<PathBuf>,
    reader: Option<mpsc::Sender<PathBuf>>,
    paused: bool,
    imported: usize,
    cancelled: usize,
    errors: Vec<String>,
    taxpayer: String,
}

impl Batch {
    pub fn start(
        files: Vec<PathBuf>,
        taxpayer: String,
        jobs: mpsc::Sender<Job>,
        mut read: impl FnMut(&Path) -> anyhow::Result<Document> + Send + 'static,
    ) -> std::io::Result<Self> {
        let (reader, paths) = mpsc::channel::<PathBuf>();
        std::thread::Builder::new().spawn(move || {
            for path in paths {
                let draft = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read(&path)))
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("Document reader stopped")));
                if jobs.send(Job::StoreDraft(path, draft)).is_err() {
                    break;
                }
            }
        })?;
        Ok(Self {
            pending: files.into(),
            reader: Some(reader),
            taxpayer,
            ..Self::default()
        })
    }
    pub fn active(&self) -> bool {
        self.current.is_some() || !self.pending.is_empty()
    }
    fn clear_queue(&mut self) {
        if let Some(guard) = self.guard.take()
            && let Err(e) = guard.clear()
        {
            self.errors.push(e.to_string());
        }
    }
    fn cancel(&mut self) {
        self.clear_queue();
        self.cancelled += self.pending.len();
        self.pending.clear();
        self.reader = None;
    }
    // Dispatch only after the previous draft has been committed or rejected.
    pub fn advance(&mut self) {
        if self.current.is_some() || self.paused {
            return;
        }
        if let Some(path) = self.pending.pop_front() {
            if self.reader.as_ref().unwrap().send(path.clone()).is_ok() {
                self.current = Some(path);
            } else {
                self.errors
                    .push("Reader unavailable. Retry remaining files.".into());
                self.cancel();
            }
        }
        if self.pending.is_empty() {
            self.reader = None;
        }
    }
    pub fn finish(&mut self, result: anyhow::Result<Document>, documents: &mut Vec<Document>) {
        let path = self.current.take().unwrap();
        match result {
            Ok(doc) => {
                documents.insert(0, doc);
                self.imported += 1;
            }
            Err(e) => self.errors.push(format!(
                "{}: {}",
                path.file_name().unwrap_or_default().to_string_lossy(),
                tr(&crate::language::document_error(&e))
            )),
        }
        if self.pending.is_empty() {
            self.clear_queue();
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if !self.active() && self.taxpayer.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong(&self.taxpayer);
            ui.label(local_format!(
                "{} imported · {} pending · {} failed",
                "{} aktarıldı · {} bekliyor · {} hata",
                self.imported,
                self.pending.len(),
                self.errors.len()
            ));
            if self.cancelled > 0 {
                ui.label(local_format!(
                    "{} cancelled",
                    "{} iptal edildi",
                    self.cancelled
                ));
            }
            if let Some(path) = &self.current {
                ui.spinner();
                ui.label(path.file_name().unwrap_or_default().to_string_lossy());
            }
            if !self.pending.is_empty() {
                if ui
                    .button(if self.paused {
                        tr("Resume")
                    } else if self.current.is_some() {
                        tr("Pause after file")
                    } else {
                        tr("Pause")
                    })
                    .clicked()
                {
                    self.paused = !self.paused;
                    self.advance();
                }
                if ui.button(tr("Cancel pending")).clicked() {
                    self.cancel();
                }
            }
            if !self.active() && ui.button(tr("Dismiss")).clicked() {
                *self = Self::default();
            }
        });
        if !self.errors.is_empty() {
            ui.collapsing(tr("Import errors"), |ui| {
                egui::ScrollArea::vertical().max_height(90.).show(ui, |ui| {
                    for error in &self.errors {
                        ui.label(error);
                    }
                });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worker::{self, Event};
    use fatrocu_core::{
        model::*,
        storage::{Settings, Store},
    };
    use std::time::Duration;

    #[test]
    fn review_during_import() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("demo.txt");
        std::fs::write(&file, "Synthetic receipt").unwrap();
        exercise(file);
    }

    #[test]
    #[ignore = "Set FATROCU_TEST_RECEIPT to a synthetic receipt image"]
    fn review_during_ocr() {
        exercise(std::env::var_os("FATROCU_TEST_RECEIPT").unwrap().into());
    }

    fn exercise(file: PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let profile = Profile::new("Demo".into(), "1234567890".into()).unwrap();
        let store = Store::open(root.path()).unwrap();
        store.save_profile(&profile).unwrap();
        let template = store.template("okc").unwrap();
        drop(store);
        let (tx, jobs) = mpsc::channel();
        let (events, rx) = mpsc::channel();
        worker::start(root.path().into(), egui::Context::default(), jobs, events);
        let timeout = Duration::from_secs(30);
        let next = || rx.recv_timeout(timeout).unwrap();
        let (entered, started) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        let bad = root.path().join("bad.png");
        let files = vec![file.clone(), bad.clone(), file];
        let mut batch = Batch::start(files, "Demo".into(), tx.clone(), move |path| {
            if path == bad {
                entered.send(())?;
                wait.recv_timeout(timeout)?;
                anyhow::bail!("Unreadable")
            }
            if fatrocu_core::ocr::supported(path) {
                fatrocu_core::ocr::draft(path, &profile, &template, DocumentKind::Receipt, None)
            } else {
                fatrocu_core::extraction::extract(
                    path,
                    &profile,
                    &template,
                    DocumentKind::Receipt,
                    &Settings::default().endpoint,
                    false,
                    false,
                )
            }
        })
        .unwrap();
        let mut docs = vec![];
        batch.advance();
        batch.paused = true;
        let Event::Imported(first) = next() else {
            panic!()
        };
        batch.finish(*first, &mut docs);
        assert_eq!(batch.imported, 1, "{:?}", batch.errors);
        batch.advance();
        assert_eq!(batch.pending.len(), 2);
        batch.paused = false;
        batch.advance();
        started.recv_timeout(timeout).unwrap();
        let mut edit = docs[0].clone();
        edit.merge_taxes = !edit.merge_taxes;
        tx.send(Job::Review(edit.clone())).unwrap();
        let Event::Snapshot(snapshot, _) = next() else {
            panic!()
        };
        assert_eq!(snapshot.documents[0].revision, edit.revision + 1);
        assert_eq!(snapshot.documents[0].merge_taxes, edit.merge_taxes);
        batch.cancel();
        assert!(batch.active());
        release.send(()).unwrap();
        let Event::Imported(second) = next() else {
            panic!()
        };
        batch.finish(*second, &mut docs);
        assert!(!batch.active());
        assert_eq!(batch.cancelled, 1);
        assert_eq!(batch.errors, ["bad.png: Unreadable"]);
        tx.send(Job::Reload).unwrap();
        let Event::Snapshot(snapshot, _) = next() else {
            panic!()
        };
        assert_eq!(snapshot.documents.len(), 1);
        assert_eq!(snapshot.documents[0].revision, edit.revision + 1);
    }
}
