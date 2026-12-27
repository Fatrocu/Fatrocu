use anyhow::{Context, Result, ensure};
use eframe::egui;
use fatrocu_core::{
    export::{self, ExportFormat},
    extraction,
    model::*,
    storage::{Settings, Store},
    update::{self, Release},
};
use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, Sender},
};

#[derive(Clone)]
pub struct Snapshot {
    pub profiles: Vec<Profile>,
    pub templates: Vec<Template>,
    pub documents: Vec<Document>,
    pub settings: Settings,
}
pub enum Job {
    Reload,
    Prepare(Box<crate::recovery::Plan>),
    PickFiles,
    Ledger(String, Option<PathBuf>),
    StoreDraft(PathBuf, Result<Document>),
    Profile {
        name: String,
        tax_id: String,
    },
    RenameProfile {
        id: String,
        name: String,
    },
    DeleteProfile(String),
    Template(Template),
    Settings(Settings),
    Review(Document),
    Approve(Document, Vec<String>),
    Reopen(String, u64),
    Delete(String, u64),
    Preview {
        id: String,
        page: u32,
    },
    Export {
        ids: Vec<String>,
        format: ExportFormat,
    },
    Backup,
    ConnectionCheck,
    CheckUpdate,
    InstallUpdate(Release),
}
pub enum Event {
    Prepared(Box<crate::recovery::Queue>, bool),
    Imported(Box<Result<Document>>),
    Snapshot(Box<Snapshot>, String),
    Error(String),
    Files(Vec<PathBuf>),
    Ledger(
        String,
        Option<(String, fatrocu_core::reconciliation::Ledger)>,
    ),
    Preview {
        id: String,
        page: u32,
        page_count: u32,
        image: Option<egui::ColorImage>,
        text: String,
    },
    Update(Release),
    Close,
}
pub fn start(root: PathBuf, ctx: egui::Context, jobs: Receiver<Job>, events: Sender<Event>) {
    std::thread::spawn(move || {
        let send = |event| {
            let _ = events.send(event);
            ctx.request_repaint();
        };
        let mut store = match Store::open(&root) {
            Ok(s) => s,
            Err(e) => {
                send(Event::Error(format!("Cannot open local data: {e:#}")));
                return;
            }
        };
        match crate::recovery::Queue::load(&root) {
            Ok(Some(q)) => send(Event::Prepared(Box::new(q), false)),
            Err(e) => send(Event::Error(e.to_string())),
            Ok(None) => {}
        }
        for job in jobs {
            let result = (|| -> Result<String> {
                match job {
                    Job::Reload => {}
                    Job::Prepare(plan) => {
                        send(Event::Prepared(
                            Box::new(crate::recovery::Queue::prepare(&root, *plan)?),
                            true,
                        ));
                        return Ok("__handled__".into());
                    }
                    Job::StoreDraft(path, draft) => {
                        let result = draft.and_then(|d| store.import(&path, d));
                        send(Event::Imported(Box::new(result)));
                        return Ok("__handled__".into());
                    }
                    Job::Ledger(id, path) => {
                        let profile = store.profile(&id)?;
                        let path = path.or_else(|| {
                            rfd::FileDialog::new()
                                .add_filter("CSV", &["csv"])
                                .pick_file()
                        });
                        let result = if let Some(path) = path {
                            let name = path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned();
                            Some((
                                name,
                                fatrocu_core::reconciliation::Ledger::read(&path, &profile)?,
                            ))
                        } else {
                            None
                        };
                        send(Event::Ledger(id, result));
                        return Ok("__handled__".into());
                    }
                    Job::PickFiles => {
                        let files = rfd::FileDialog::new()
                            .add_filter(
                                crate::language::tr("Documents"),
                                &["pdf", "png", "jpg", "jpeg", "xml", "html", "htm", "txt"],
                            )
                            .pick_files()
                            .unwrap_or_default();
                        send(Event::Files(files));
                        return Ok("__handled__".into());
                    }
                    Job::Profile { name, tax_id } => {
                        store.save_profile(&Profile::new(name, tax_id)?)?
                    }
                    Job::RenameProfile { id, name } => {
                        let mut p = store.profile(&id)?;
                        p.legal_name = name;
                        store.save_profile(&p)?;
                    }
                    Job::DeleteProfile(id) => store.delete_profile(&id)?,
                    Job::Template(t) => store.save_template(&t)?,
                    Job::Settings(s) => store.save_settings(&s)?,
                    Job::Review(mut d) => store.review(&mut d)?,
                    Job::Approve(d, ack) => {
                        let issues = d.issues();
                        let ack: Vec<_> = ack
                            .into_iter()
                            .filter(|path| {
                                issues.iter().any(|i| i.path == *path && i.acknowledgeable)
                            })
                            .collect();
                        store.review_and_approve(d, &ack)?;
                    }
                    Job::Reopen(id, revision) => {
                        store.reopen(&id, revision)?;
                    }
                    Job::Delete(id, revision) => store.delete(&id, revision)?,
                    Job::Preview { id, page } => {
                        let path = store.source(&id)?;
                        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                        let temp = tempfile::tempdir()?;
                        let image_path = if ext == "pdf" {
                            let target = temp.path().join("preview.png");
                            extraction::render_page(&path, page, &target)?;
                            Some(target)
                        } else if matches!(ext, "png" | "jpg" | "jpeg") {
                            Some(path.clone())
                        } else {
                            None
                        };
                        let (image, text) = if let Some(path) = image_path {
                            let image = image::ImageReader::open(path)?
                                .with_guessed_format()?
                                .decode()?
                                .to_rgba8();
                            let dimensions = [image.width() as usize, image.height() as usize];
                            (
                                Some(egui::ColorImage::from_rgba_unmultiplied(
                                    dimensions,
                                    image.as_raw(),
                                )),
                                String::new(),
                            )
                        } else {
                            (None, std::fs::read_to_string(&path)?)
                        };
                        send(Event::Preview {
                            page_count: extraction::page_count(&path)?,
                            id,
                            page,
                            image,
                            text,
                        });
                        return Ok("Source loaded".into());
                    }
                    Job::Export { ids, format } => {
                        return export_job(&store, &ids, format, pick_export_path(format));
                    }
                    Job::Backup => {
                        return backup_job(&store, pick_backup_folder(), |parent| {
                            let name = format!(
                                "Fatrocu-backup-{}",
                                std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)?
                                    .as_secs()
                            );
                            Ok(parent.join(name))
                        });
                    }
                    Job::ConnectionCheck => {
                        store.settings()?.endpoint.health()?;
                        return Ok("Model connection is healthy".into());
                    }
                    Job::CheckUpdate => {
                        let release = update::check("Fatrocu", &root.join("updates"), true)?;
                        if update::newer(&release, env!("CARGO_PKG_VERSION"))? {
                            send(Event::Update(release));
                        } else {
                            return Ok("You are using the latest stable release".into());
                        }
                    }
                    Job::InstallUpdate(release) => {
                        let staged = update::stage(&release, true)?;
                        let executable = std::env::current_exe()?;
                        update::launch_helper(
                            &staged,
                            executable.parent().context("Missing installation folder")?,
                            Some(&executable),
                        )?;
                        send(Event::Close);
                    }
                }
                Ok("Saved".into())
            })();
            match result {
                Ok(message) if message == "__handled__" => {}
                Ok(message) => match snapshot(&store) {
                    Ok(s) => send(Event::Snapshot(Box::new(s), message)),
                    Err(e) => send(Event::Error(format!("{e:#}"))),
                },
                Err(e) => send(Event::Error(crate::language::document_error(&e))),
            }
        }
    });
}
fn pick_export_path(format: ExportFormat) -> Option<PathBuf> {
    let extension = match format {
        ExportFormat::Xlsx => "xlsx",
        ExportFormat::Csv => "csv",
        ExportFormat::Json => "json",
    };
    rfd::FileDialog::new()
        .set_file_name(format!("Fatrocu-export.{extension}"))
        .add_filter(extension, &[extension])
        .save_file()
}
fn pick_backup_folder() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(crate::language::tr(
            "Choose a parent folder for a new backup",
        ))
        .pick_folder()
}

// Export and Backup report their own outcome. Falling through to the generic
// "Saved" message would claim a save even when the picker was cancelled.
fn export_job(
    store: &Store,
    ids: &[String],
    format: ExportFormat,
    destination: Option<PathBuf>,
) -> Result<String> {
    ensure!(!ids.is_empty(), "Select approved documents first");
    let Some(path) = destination else {
        return Ok(crate::language::tr("Export cancelled").into());
    };
    let documents = ids
        .iter()
        .map(|id| store.document(id))
        .collect::<Result<Vec<_>>>()?;
    export::export(&documents, format, &path)?;
    Ok(local_format!(
        "Exported {} documents to {}",
        "{} belge aktarıldı · {}",
        documents.len(),
        path.display()
    ))
}

fn backup_job(
    store: &Store,
    parent: Option<PathBuf>,
    destination: impl FnOnce(PathBuf) -> Result<PathBuf>,
) -> Result<String> {
    let Some(parent) = parent else {
        return Ok(crate::language::tr("Backup cancelled").into());
    };
    let path = destination(parent)?;
    store.backup(&path)?;
    Ok(local_format!(
        "Backup saved to {}",
        "Yedek kaydedildi · {}",
        path.display()
    ))
}
fn snapshot(store: &Store) -> Result<Snapshot> {
    Ok(Snapshot {
        profiles: store.profiles()?,
        templates: store.templates()?,
        documents: store.documents()?,
        settings: store.settings()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approved_store(root: &std::path::Path) -> (Store, String) {
        let store = Store::open(root).unwrap();
        let profile = Profile::new("Synthetic".into(), "1234567890".into()).unwrap();
        store.save_profile(&profile).unwrap();
        let template = store.template("okc").unwrap();
        let source = root.join("synthetic.txt");
        std::fs::write(&source, "Synthetic receipt").unwrap();
        let mut document = Document::blank(&profile, &template, DocumentKind::Receipt);
        for (key, value) in [
            ("document_number", "SYN-1"),
            ("date", "2026-01-02"),
            ("seller_tax_id", "1234567890"),
            ("seller_name", "Synthetic Seller"),
            ("gross_total", "100.00"),
            ("currency", "TRY"),
        ] {
            document
                .fields
                .insert(key.into(), Field::new(Some(value.into())));
        }
        let mut document = store.import(&source, document).unwrap();
        let ack = document
            .issues()
            .into_iter()
            .map(|issue| issue.path)
            .collect::<Vec<_>>();
        store.review_and_approve(document.clone(), &ack).unwrap();
        document.status = ReviewStatus::Approved;
        (store, document.id)
    }

    #[test]
    fn cancelled_export_never_reports_a_save() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let (store, id) = approved_store(&data);
        let message =
            export_job(&store, std::slice::from_ref(&id), ExportFormat::Csv, None).unwrap();
        assert_eq!(message, crate::language::tr("Export cancelled"));
        assert_ne!(message, "Saved");
        assert_ne!(message, crate::language::tr("Saved"));
        let err = export_job(&store, &[], ExportFormat::Csv, None).unwrap_err();
        assert!(err.to_string().contains("Select approved documents"));
    }

    #[test]
    fn completed_export_and_failure_messages_stay_intact() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let (store, id) = approved_store(&data);
        let output = root.path().join("out.csv");
        let message = export_job(
            &store,
            std::slice::from_ref(&id),
            ExportFormat::Csv,
            Some(output.clone()),
        )
        .unwrap();
        assert!(
            message.starts_with(if crate::language::turkish() {
                "1 belge aktarıldı · "
            } else {
                "Exported 1 documents to "
            }),
            "{message}"
        );
        assert!(message.contains("out.csv"), "{message}");
        assert!(output.exists());
        let again = export_job(
            &store,
            std::slice::from_ref(&id),
            ExportFormat::Csv,
            Some(output),
        )
        .unwrap_err();
        assert!(again.to_string().contains("Export destination exists"));
    }

    #[test]
    fn cancelled_backup_never_reports_a_save() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let (store, _) = approved_store(&data);
        let message = backup_job(&store, None, Ok).unwrap();
        assert_eq!(message, crate::language::tr("Backup cancelled"));
        assert_ne!(message, "Saved");
        assert_ne!(message, crate::language::tr("Saved"));
    }

    #[test]
    fn completed_backup_names_the_destination_and_failures_stay_intact() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let (store, _) = approved_store(&data);
        let parent = root.path().join("backups");
        std::fs::create_dir(&parent).unwrap();
        let destination = parent.join("Fatrocu-backup-1");
        let target = destination.clone();
        let message = backup_job(&store, Some(parent), |_| Ok(target)).unwrap();
        assert!(
            message.starts_with(if crate::language::turkish() {
                "Yedek kaydedildi · "
            } else {
                "Backup saved to "
            }),
            "{message}"
        );
        assert!(message.contains("Fatrocu-backup-1"), "{message}");
        assert!(destination.is_dir());
        let target = destination.clone();
        let again = backup_job(&store, Some(destination), |_| Ok(target)).unwrap_err();
        assert!(again.to_string().contains("must not exist"), "{again:#}");
    }

    #[test]
    fn cancellation_status_is_localized() {
        let root = tempfile::tempdir().unwrap();
        crate::language::load(root.path());
        crate::language::save(root.path(), true).unwrap();
        assert_eq!(
            crate::language::tr("Export cancelled"),
            "Dışa aktarma iptal edildi"
        );
        assert_eq!(
            crate::language::tr("Backup cancelled"),
            "Yedekleme iptal edildi"
        );
        crate::language::save(root.path(), false).unwrap();
        assert_eq!(crate::language::tr("Export cancelled"), "Export cancelled");
        assert_eq!(crate::language::tr("Backup cancelled"), "Backup cancelled");
    }
}
