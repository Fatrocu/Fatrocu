//! A single local-only import journal. Never persist endpoint settings or consent.
use crate::{App, batch::Batch, tr, worker::Job};
use anyhow::{Context, Result, ensure};
use eframe::egui;
use fatrocu_core::{model::*, storage::source_digest};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    sync::mpsc,
};

#[derive(Serialize, Deserialize)]
pub struct Plan {
    pub profile: Profile,
    pub template: Template,
    pub kind: DocumentKind,
    pub local: bool,
    pub detect: bool,
    pub merge: bool,
    pub files: Vec<PathBuf>,
    pub expected: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct Item {
    id: String,
    hash: Option<String>,
}
#[derive(Serialize, Deserialize)]
pub struct Queue {
    plan: Plan,
    items: Vec<Item>,
    #[serde(skip)]
    guard: Option<Guard>,
}
pub struct Guard {
    path: PathBuf,
    _lock: File,
}
impl Guard {
    fn acquire(root: &Path) -> Result<Self> {
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("local-import.lock"))?;
        lock.try_lock()
            .context("Another window is importing documents")?;
        Ok(Self {
            path: root.join("local-import.json"),
            _lock: lock,
        })
    }
    pub fn clear(&self) -> Result<()> {
        fs::remove_file(&self.path)?;
        Ok(())
    }
}
impl Queue {
    pub fn prepare(root: &Path, plan: Plan) -> Result<Self> {
        let guard = Guard::acquire(root)?;
        let items = plan
            .files
            .iter()
            .map(|file| {
                let hash = source_digest(file)
                    .ok()
                    .filter(|h| plan.expected.as_ref().is_none_or(|e| h == e));
                Item {
                    id: Document::blank(&plan.profile, &plan.template, plan.kind).id,
                    hash,
                }
            })
            .collect();
        let queue = Self {
            plan,
            items,
            guard: Some(guard),
        };
        let mut scratch = tempfile::NamedTempFile::new_in(root)?;
        serde_json::to_writer(&mut scratch, &queue)?;
        scratch.as_file().sync_all()?;
        scratch.persist_noclobber(root.join("local-import.json"))?;
        Ok(queue)
    }

    pub fn load(root: &Path) -> Result<Option<Self>> {
        if !root.join("local-import.json").try_exists()? {
            return Ok(None);
        }
        let guard = Guard::acquire(root)?;
        ensure!(
            guard.path.symlink_metadata()?.is_file(),
            "Invalid import journal"
        );
        let mut queue: Self = serde_json::from_reader(File::open(&guard.path)?)?;
        ensure!(
            queue.items.len() == queue.plan.files.len(),
            "Invalid import journal"
        );
        queue.guard = Some(guard);
        Ok(Some(queue))
    }
    fn remaining(&self, docs: &[Document]) -> Vec<(PathBuf, &Item)> {
        let done: std::collections::HashSet<_> = docs
            .iter()
            .filter(|d| d.profile_id == self.plan.profile.id)
            .map(|d| &d.id)
            .collect();
        self.plan
            .files
            .iter()
            .cloned()
            .zip(&self.items)
            .filter(|(_, item)| !done.contains(&item.id))
            .collect()
    }
    fn start(&mut self, docs: &[Document], tx: mpsc::Sender<Job>) -> Result<Option<Batch>> {
        let pending = self.remaining(docs);
        if pending.is_empty() {
            self.guard.as_ref().unwrap().clear()?;
            return Ok(None);
        }
        let files = pending.iter().map(|(p, _)| p.clone()).collect();
        let mut items = pending
            .into_iter()
            .map(|(_, i)| (i.id.clone(), i.hash.clone()))
            .collect::<Vec<_>>()
            .into_iter();
        let p = self.plan.profile.clone();
        let t = self.plan.template.clone();
        let Plan {
            kind,
            local,
            detect,
            merge,
            ..
        } = self.plan;
        let mut batch = Batch::start(files, p.legal_name.clone(), tx, move |path| {
            let (id, hash) = items.next().context("Missing import job")?;
            let hash = hash.context("Source unavailable or changed")?;
            let mut d = if detect {
                ensure!(
                    fatrocu_core::ocr::supported(path),
                    "Automatic type detection requires an image or single-page PDF"
                );
                fatrocu_core::ocr::draft_detected(path, &p, &t, Some(&hash))?
            } else if local && fatrocu_core::ocr::supported(path) {
                fatrocu_core::ocr::draft(path, &p, &t, kind, Some(&hash))?
            } else {
                fatrocu_core::extraction::extract(
                    path,
                    &p,
                    &t,
                    kind,
                    &Default::default(),
                    false,
                    false,
                )?
            };
            ensure!(d.source_sha256 == hash, "Source unavailable or changed");
            d.id = id;
            d.merge_taxes = merge;
            Ok(d)
        })?;
        batch.guard = self.guard.take();
        Ok(Some(batch))
    }
}
impl App {
    pub fn resume_local(&mut self) {
        let Some(queue) = self.recovery.as_mut() else {
            return;
        };
        if !self.snapshot.profiles.contains(&queue.plan.profile)
            || !self.snapshot.templates.contains(&queue.plan.template)
        {
            self.error = "Taxpayer or template changed. Discard and import again.".into();
            return;
        }
        match queue.start(&self.snapshot.documents, self.tx.clone()) {
            Ok(batch) => {
                self.recovery = None;
                self.batch = batch.unwrap_or_default();
                self.error.clear();
                self.status = "Ready".into();
                self.batch.advance();
            }
            Err(e) => self.error = e.to_string(),
        }
    }
    pub fn recovery_bar(&mut self, ui: &mut egui::Ui) {
        let Some(queue) = &self.recovery else { return };
        let p = &queue.plan.profile;
        let pending = queue.remaining(&self.snapshot.documents);
        let mut resume = false;
        let mut discard = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!(
                "{} · {} · {} · {}",
                tr("Interrupted import"),
                p.legal_name,
                p.tax_id,
                pending.len()
            ));
            resume = ui
                .add_enabled(!self.busy, egui::Button::new(tr("Resume")))
                .clicked();
            discard = ui.button(tr("Discard pending")).clicked();
        });
        ui.collapsing(tr("Pending files"), |ui| {
            egui::ScrollArea::vertical()
                .max_height(100.)
                .show(ui, |ui| {
                    for (path, _) in pending {
                        ui.label(path.display().to_string());
                    }
                });
        });
        if discard {
            match queue.guard.as_ref().unwrap().clear() {
                Ok(()) => self.recovery = None,
                Err(e) => self.error = e.to_string(),
            }
        } else if resume {
            self.resume_local();
        }
    }
}

#[test]
fn restart_after_commit_skips_saved_ids_rejects_changes_and_continues() {
    use fatrocu_core::storage::Store;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let store = Store::open(root).unwrap();
    let profile = Profile::new("Synthetic".into(), "1234567890".into()).unwrap();
    store.save_profile(&profile).unwrap();
    let template = Template::builtin(DocumentKind::EArchive);
    let files: Vec<_> = (1..=3)
        .map(|i| {
            let path = root.join(format!("{i}.txt"));
            fs::write(&path, format!("Invoice number: TEST-{i}")).unwrap();
            path
        })
        .collect();
    let mut plan = Queue::prepare(
        root,
        Plan {
            profile,
            template,
            kind: DocumentKind::EArchive,
            local: false,
            detect: false,
            merge: false,
            files: files.clone(),
            expected: None,
        },
    )
    .unwrap();
    assert!(Queue::load(root).is_err());
    let (tx, rx) = mpsc::channel();
    let mut batch = plan.start(&[], tx.clone()).unwrap().unwrap();
    let read = |batch: &mut Batch| {
        batch.advance();
        let Job::StoreDraft(path, draft) =
            rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap()
        else {
            panic!()
        };
        draft.and_then(|d| store.import(&path, d))
    };
    let first = read(&mut batch).unwrap();
    drop(batch);
    fs::write(&files[1], "Changed").unwrap();
    let mut queue = Queue::load(root).unwrap().unwrap();
    let mut docs = store.documents().unwrap();
    assert_eq!(queue.remaining(&docs).len(), 2);
    let mut resumed = queue.start(&docs, tx).unwrap().unwrap();
    let invalid = read(&mut resumed);
    assert!(invalid.is_err());
    resumed.finish(invalid, &mut docs);
    let last = read(&mut resumed);
    assert_eq!(last.as_ref().unwrap().file_name, "3.txt");
    resumed.finish(last, &mut docs);
    assert!(Queue::load(root).unwrap().is_none());
    assert_eq!(store.documents().unwrap().len(), 2);
    assert_eq!(store.document(&first.id).unwrap(), first);
}
