#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod language;
use language::tr;
macro_rules! local_format {
    ($en:literal, $tr:literal, $($args:tt)*) => {
        if crate::language::turkish() {format!($tr,$($args)*)} else {format!($en,$($args)*)}
    };
}
mod account;
mod assistant;
mod batch;
mod design;
mod inbox;
mod matching;
mod recovery;
mod worker;
use eframe::egui;
use fatrocu_core::{
    export::ExportFormat,
    model::*,
    storage::Settings,
    update::{self, Release},
};
use std::{collections::BTreeSet, path::PathBuf, sync::mpsc};
use worker::{Event, Job, Snapshot};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1320.0, 850.0])
            .with_min_inner_size([980.0, 680.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "Fatrocu 3.1",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
#[derive(Default, PartialEq)]
enum Page {
    #[default]
    Dashboard,
    Reconcile,
    Agent,
    Review,
    Approved,
    Settings,
}
struct App {
    account: account::Account,
    agent: assistant::State,
    matching: matching::Workspace,
    logo: egui::TextureHandle,
    inbox: Option<inbox::Inbox>,
    root: PathBuf,
    page: Page,
    tx: mpsc::Sender<Job>,
    rx: mpsc::Receiver<Event>,
    snapshot: Snapshot,
    status: String,
    error: String,
    busy: bool,
    recovery: Option<Box<recovery::Queue>>,
    batch: batch::Batch,
    profile: String,
    template: String,
    kind: DocumentKind,
    merge: bool,
    no_model: bool,
    local_ocr: bool,
    detect_okc: bool,
    settings: Settings,
    profile_name: String,
    profile_tax_id: String,
    template_draft: Template,
    new_key: String,
    new_label: String,
    editing: Option<Document>,
    selected: BTreeSet<String>,
    ack: BTreeSet<String>,
    dirty: bool,
    preview: Option<egui::TextureHandle>,
    source_text: String,
    preview_page: u32,
    preview_pages: u32,
    selected_region: Option<Region>,
    pending_files: Option<Vec<PathBuf>>,
    consent_endpoint: Option<fatrocu_core::inference::Endpoint>,
    release: Option<Release>,
    delete_confirmation: Option<(String, u64)>,
    pending_review: Option<Document>,
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (tx, jobs) = mpsc::channel();
        let (events, rx) = mpsc::channel();
        let root = fatrocu_core::storage::default_data_dir()
            .unwrap_or_else(|_| PathBuf::from("Fatrocu-data"));
        language::load(&root);
        worker::start(root.clone(), cc.egui_ctx.clone(), jobs, events.clone());
        let context = cc.egui_ctx.clone();
        let data_root = root.clone();
        std::thread::spawn(move || {
            if cfg!(windows)
                && std::env::var_os("FATROCU_NO_UPDATE_CHECK").is_none()
                && let Ok(release) = update::check("Fatrocu", &root.join("updates"), false)
                && update::newer(&release, env!("CARGO_PKG_VERSION")).unwrap_or(false)
            {
                let _ = events.send(Event::Update(release));
                context.request_repaint();
            }
        });
        let _ = tx.send(Job::Reload);
        let settings = Settings::default();
        let mut template_draft = Template::builtin(DocumentKind::EArchive);
        template_draft.id = "custom_invoice".into();
        template_draft.name = "Custom invoice".into();
        template_draft.builtin = false;
        Self {
            account: Default::default(),
            agent: Default::default(),
            matching: Default::default(),
            logo: design::setup(&cc.egui_ctx),
            page: Page::Dashboard,
            inbox: None,
            root: data_root,
            tx,
            rx,
            snapshot: Snapshot {
                profiles: vec![],
                templates: vec![],
                documents: vec![],
                settings: settings.clone(),
            },
            status: "Loading local workspace...".into(),
            error: if std::env::args().any(|a| a == "--update-failed") {
                "Update installation failed. Check the installation or retry from Settings.".into()
            } else {
                String::new()
            },
            busy: true,
            recovery: None,
            batch: batch::Batch::default(),
            profile: String::new(),
            template: "okc".into(),
            kind: DocumentKind::Receipt,
            merge: true,
            no_model: false,
            local_ocr: true,
            detect_okc: true,
            settings,
            profile_name: String::new(),
            profile_tax_id: String::new(),
            template_draft,
            new_key: String::new(),
            new_label: String::new(),
            editing: None,
            selected: BTreeSet::new(),
            ack: BTreeSet::new(),
            dirty: false,
            preview: None,
            source_text: String::new(),
            preview_page: 1,
            preview_pages: 1,
            selected_region: None,
            pending_files: None,
            consent_endpoint: None,
            release: None,
            delete_confirmation: None,
            pending_review: None,
        }
    }
    fn send(&mut self, job: Job) {
        if self.tx.send(job).is_ok() {
            self.busy = true;
            self.error.clear();
            self.status = "Working...".into();
        } else {
            self.error = "Background worker stopped. Restart the application.".into();
        }
    }
    fn events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Prepared(queue, auto) => {
                    self.recovery = Some(queue);
                    if auto {
                        self.busy = false;
                        self.resume_local();
                    }
                }
                Event::Imported(result) => {
                    self.agent.invalidate();
                    self.matching.invalidate();
                    self.batch.finish(*result, &mut self.snapshot.documents);
                }
                Event::Ledger(profile, ledger) => {
                    self.busy = false;
                    self.status = "Ready".into();
                    if profile == self.profile
                        && let Some((name, ledger)) = ledger
                    {
                        self.agent.invalidate();
                        self.matching.set_ledger(profile, name, ledger);
                    }
                }
                Event::Snapshot(snapshot, message) => {
                    self.busy = false;
                    if self.snapshot.settings.endpoint.url != snapshot.settings.endpoint.url
                        || self.snapshot.settings.endpoint.model != snapshot.settings.endpoint.model
                        || self.snapshot.settings.endpoint.protocol
                            != snapshot.settings.endpoint.protocol
                    {
                        self.agent.invalidate();
                    }
                    refresh_settings(
                        &mut self.settings,
                        &self.snapshot.settings,
                        &snapshot.settings,
                    );
                    if !snapshot.profiles.iter().any(|p| p.id == self.profile) {
                        let next = snapshot
                            .profiles
                            .first()
                            .map(|p| p.id.clone())
                            .unwrap_or_default();
                        self.switch_profile(next);
                    }
                    self.selected.retain(|id| {
                        snapshot.documents.iter().any(|d| {
                            d.id == *id
                                && d.profile_id == self.profile
                                && d.status == ReviewStatus::Approved
                        })
                    });
                    if let Some(d) = &mut self.editing {
                        if let Some(latest) = snapshot.documents.iter().find(|v| v.id == d.id) {
                            if latest.revision != d.revision {
                                *d = latest.clone();
                                self.dirty = false;
                                self.ack.clear();
                            }
                        } else {
                            self.editing = None;
                        }
                    }
                    if self.snapshot.documents != snapshot.documents
                        || self.snapshot.profiles != snapshot.profiles
                    {
                        self.agent.invalidate();
                        self.matching.invalidate();
                    }
                    self.snapshot = *snapshot;
                    self.status = message;
                }
                Event::Error(error) => {
                    self.error = error;
                    self.busy = false;
                    self.status = "Operation failed".into();
                }
                Event::Files(files) => {
                    self.busy = false;
                    self.status = "Ready".into();
                    if !files.is_empty() {
                        self.import(files);
                    }
                }
                Event::Preview {
                    id,
                    page,
                    page_count,
                    image,
                    text,
                } => {
                    self.busy = false;
                    if self.editing.as_ref().is_some_and(|d| d.id == id)
                        && self.preview_page == page
                    {
                        self.preview = image.map(|im| {
                            ctx.load_texture(
                                format!("{id}-{page}"),
                                im,
                                egui::TextureOptions::LINEAR,
                            )
                        });
                        self.source_text = text;
                        self.preview_pages = page_count;
                    }
                }
                Event::Update(release) => {
                    self.release = Some(release);
                }
                Event::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }
    }
    fn import(&mut self, files: Vec<PathBuf>) {
        if self.profile.is_empty() {
            self.error = "Create and select a taxpayer profile before importing documents.".into();
            return;
        }
        if files.is_empty() {
            return;
        }
        let endpoint = self.snapshot.settings.endpoint.clone();
        if endpoint.is_remote() && !self.no_model && !self.local_ocr {
            self.pending_files = Some(files);
            self.consent_endpoint = Some(endpoint);
        } else {
            self.import_with(files, endpoint, false, None);
        }
    }
    fn import_with(
        &mut self,
        files: Vec<PathBuf>,
        endpoint: fatrocu_core::inference::Endpoint,
        consent: bool,
        expected: Option<String>,
    ) {
        let Some(profile) = self
            .snapshot
            .profiles
            .iter()
            .find(|p| p.id == self.profile)
            .cloned()
        else {
            self.error = "Select a taxpayer first.".into();
            return;
        };
        let Some(template) = self
            .snapshot
            .templates
            .iter()
            .find(|t| t.id == self.template)
            .cloned()
        else {
            self.error = "Select a template first.".into();
            return;
        };
        let (local, kind, merge, use_model) = (
            self.local_ocr,
            self.kind,
            self.merge,
            !self.local_ocr && !self.no_model,
        );
        let detect = local && self.detect_okc && kind != DocumentKind::EArchive;
        if !use_model {
            self.send(Job::Prepare(Box::new(recovery::Plan {
                profile,
                template,
                kind,
                local,
                detect,
                merge,
                files,
                expected,
            })));
            return;
        }
        match batch::Batch::start(
            files,
            profile.legal_name.clone(),
            self.tx.clone(),
            move |file| {
                let mut draft = fatrocu_core::extraction::extract(
                    file, &profile, &template, kind, &endpoint, consent, true,
                )?;
                draft.merge_taxes = merge;
                Ok(draft)
            },
        ) {
            Ok(batch) => {
                self.batch = batch;
                self.batch.advance();
                self.error.clear();
                self.status = "Ready".into();
            }
            Err(e) => self.error = format!("Cannot start import: {e}"),
        }
    }
    fn can_import(&self) -> bool {
        !self.busy
            && self.recovery.is_none()
            && !self.batch.active()
            && self.pending_files.is_none()
            && self.delete_confirmation.is_none()
    }
    fn switch_profile(&mut self, id: String) {
        if self.profile == id {
            return;
        }
        self.profile = id;
        self.delete_confirmation = None;
        self.pending_review = None;
        self.dirty = false;
        self.ack.clear();
        self.selected_region = None;
        self.selected.clear();
        self.editing = None;
        self.preview = None;
        self.source_text.clear();
        self.pending_files = None;
        self.consent_endpoint = None;
        self.matching = Default::default();
        self.agent.invalidate();
        self.agent = Default::default();
        self.inbox = None;
    }
    fn open_review(&mut self, d: Document) {
        if self.dirty {
            self.pending_review = Some(d);
            return;
        }
        self.switch_profile(d.profile_id.clone());
        self.preview = None;
        self.source_text.clear();
        self.preview_page = 1;
        self.preview_pages = 1;
        self.selected_region = None;
        self.ack.clear();
        self.dirty = false;
        let id = d.id.clone();
        self.editing = Some(d);
        self.page = Page::Review;
        self.send(Job::Preview { id, page: 1 });
    }
    fn dashboard(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.heading(tr("Import documents"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.account.show(ui, &self.root)
            });
        });
        ui.add_space(4.);
        ui.horizontal_wrapped(|ui| {
            ui.weak(tr("Taxpayer"));
            let mut chosen = self.profile.clone();
            ui.add_enabled_ui(
                !self.dirty && !self.busy && self.pending_files.is_none(),
                |ui| {
                    egui::ComboBox::from_id_salt("Taxpayer")
                        .selected_text(
                            self.snapshot
                                .profiles
                                .iter()
                                .find(|p| p.id == self.profile)
                                .map(|p| p.legal_name.as_str())
                                .unwrap_or(tr("Select a profile")),
                        )
                        .show_ui(ui, |ui| {
                            for p in &self.snapshot.profiles {
                                ui.selectable_value(
                                    &mut chosen,
                                    p.id.clone(),
                                    format!("{} · {}", p.legal_name, p.tax_id),
                                );
                            }
                        })
                },
            );
            self.switch_profile(chosen);
            if ui.button(tr("New taxpayer")).clicked() {
                self.page = Page::Settings;
            }
        });
        ui.horizontal_wrapped(|ui| {
            if self.local_ocr && ui.selectable_label(self.detect_okc, tr("Auto")).clicked() {
                self.detect_okc = true;
                self.kind = DocumentKind::Receipt;
                self.template = "okc".into();
            }
            for (kind, label) in [
                (DocumentKind::EArchive, "Invoice"),
                (DocumentKind::Receipt, "Receipt"),
                (DocumentKind::ZReport, "Z report"),
                (DocumentKind::Utts, "UTTS / fuel slip"),
            ] {
                if ui
                    .selectable_label(
                        (!self.local_ocr || !self.detect_okc) && self.kind == kind,
                        tr(label),
                    )
                    .clicked()
                {
                    self.detect_okc = false;
                    self.kind = kind;
                    self.template = Template::builtin(kind).id;
                }
            }
        });
        ui.collapsing(tr("Reading options"), |ui| {
        ui.horizontal_wrapped(|ui|{
            ui.weak(tr("Template"));
            egui::ComboBox::from_id_salt("Template")
                .selected_text(
                    self.snapshot
                        .templates
                        .iter()
                        .find(|t| t.id == self.template)
                        .map(|t| if t.builtin { tr(&t.name) } else { &t.name })
                        .unwrap_or(tr("Select a template")),
                )
                .show_ui(ui, |ui| {
                    for t in &self.snapshot.templates {
                        if ui
                            .selectable_value(
                                &mut self.template,
                                t.id.clone(),
                                if t.builtin { tr(&t.name) } else { &t.name },
                            )
                            .clicked()
                        {
                            self.kind = t.family;self.detect_okc=false;
                        }
                    }
                });
        });
            ui.checkbox(
                &mut self.merge,
                tr("Merge tax rows with the same type and rate"),
            );
            ui.checkbox(&mut self.local_ocr, tr("Local OCR drafts"));
            if self.local_ocr {
                ui.small(tr("Local parsing · UBL XML, invoice PDFs and receipt images. Check scanned pages before approval."));
            } else {
                ui.checkbox(
                    &mut self.no_model,
                    tr("Manual / deterministic import without model inference"),
                );
            }
        });
        if !self.local_ocr && !self.no_model {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!(
                    "{} · {}",
                    tr("Model enabled"),
                    self.snapshot.settings.endpoint.model
                ),
            );
        }
        ui.add_space(6.);
        design::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(6.0);
                ui.heading(tr("Drop PDF, XML, HTML, JPG or PNG files here"));
                ui.weak("PDF   ·   XML   ·   HTML   ·   JPG   ·   PNG");
                if ui
                    .add_enabled(
                        self.can_import() && !self.profile.is_empty(),
                        design::primary(tr("Choose documents")),
                    )
                    .clicked()
                {
                    self.send(Job::PickFiles);
                }
                ui.add_space(6.0);
            });
        });
        ui.add_space(20.0);
        let selected = ui
            .add_enabled_ui(self.can_import(), |ui| {
                inbox::Inbox::show(&mut self.inbox, ui, &self.root, &self.profile)
            })
            .inner;
        if let Some((path, expected)) = selected {
            if self.local_ocr && !self.profile.is_empty() {
                self.import_with(
                    vec![path],
                    self.snapshot.settings.endpoint.clone(),
                    false,
                    expected,
                );
            } else {
                self.import(vec![path]);
            }
        }
        ui.separator();
        self.queue(ui);
    }
    fn queue(&mut self, ui: &mut egui::Ui) {
        ui.heading(tr("Needs review"));
        let mut docs = self
            .snapshot
            .documents
            .iter()
            .filter(|d| d.profile_id == self.profile && d.status == ReviewStatus::Review)
            .peekable();
        if docs.peek().is_none() {
            ui.weak(tr("No documents waiting for review."));
            return;
        }
        let mut open = None;
        let width = (ui.available_width() - 495.).clamp(150., 490.);
        egui::Grid::new("queue")
            .num_columns(6)
            .min_row_height(35.)
            .spacing([18., 5.])
            .striped(true)
            .show(ui, |ui| {
                for header in ["File", "Type", "Date", "Total", "Checks", ""] {
                    ui.weak(tr(header));
                }
                ui.end_row();
                for d in docs {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 30.),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add(egui::Label::new(&d.file_name).truncate())
                                .on_hover_text(&d.file_name);
                        },
                    );
                    ui.label(language::kind(d.kind));
                    ui.label(d.value("date"));
                    ui.strong(d.value("gross_total"));
                    ui.weak(d.issues().len().to_string());
                    if ui
                        .add_enabled(!self.busy, egui::Button::new(tr("Review")))
                        .clicked()
                    {
                        open = Some(d.clone());
                    }
                    ui.end_row();
                }
            });
        if let Some(d) = open {
            self.open_review(d);
        }
    }
    fn source_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading(tr("Source document"));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !self.busy && self.preview_page > 1,
                    egui::Button::new(tr("Previous page")),
                )
                .clicked()
            {
                self.preview_page -= 1;
                self.preview = None;
                if let Some(d) = &self.editing {
                    self.send(Job::Preview {
                        id: d.id.clone(),
                        page: self.preview_page,
                    });
                }
            }
            ui.label(local_format!(
                "Page {} of {}",
                "Sayfa {} / {}",
                self.preview_page,
                self.preview_pages
            ));
            if ui
                .add_enabled(
                    !self.busy && self.preview_page < self.preview_pages,
                    egui::Button::new(tr("Next page")),
                )
                .clicked()
            {
                self.preview_page += 1;
                self.preview = None;
                if let Some(d) = &self.editing {
                    self.send(Job::Preview {
                        id: d.id.clone(),
                        page: self.preview_page,
                    });
                }
            }
        });
        egui::ScrollArea::both().show(ui, |ui| {
            if let Some(texture) = &self.preview {
                let size = texture.size_vec2();
                let width = ui.available_width().max(100.0);
                let response = ui.add(
                    egui::Image::new((texture.id(), size))
                        .fit_to_exact_size(egui::vec2(width, width * size.y / size.x)),
                );
                if let Some(r) = &self.selected_region
                    && r.page == self.preview_page
                {
                    let rect = egui::Rect::from_min_size(
                        response.rect.min
                            + egui::vec2(r.x * response.rect.width(), r.y * response.rect.height()),
                        egui::vec2(
                            r.width * response.rect.width(),
                            r.height * response.rect.height(),
                        ),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        1.0,
                        egui::Stroke::new(2.0, egui::Color32::from_rgb(220, 85, 45)),
                        egui::StrokeKind::Inside,
                    );
                }
            } else if !self.source_text.is_empty() {
                ui.add(egui::Label::new(&self.source_text).selectable(true));
            } else if self.busy {
                ui.label(tr("Loading preview…"));
            } else {
                ui.label(tr("Preview unavailable."));
                if ui.button(tr("Retry preview")).clicked()
                    && let Some(d) = &self.editing
                {
                    self.send(Job::Preview {
                        id: d.id.clone(),
                        page: self.preview_page,
                    });
                }
            }
        });
        if self.selected_region.is_none() {
            ui.label(tr(
                "No source coordinates were extracted for the selected field.",
            ));
        }
    }
    fn review(&mut self, ui: &mut egui::Ui) {
        let Some(mut d) = self.editing.take() else {
            self.queue(ui);
            return;
        };
        if ui
            .add_enabled(
                !self.dirty && !self.busy,
                egui::Button::new(tr("All pending documents")),
            )
            .clicked()
        {
            ui.ctx().request_repaint();
            return;
        }
        ui.heading(&d.file_name);
        if let Some(profile) = self.snapshot.profiles.iter().find(|p| p.id == d.profile_id) {
            ui.weak(&profile.legal_name);
        }
        ui.label(format!("{} · v{}", language::kind(d.kind), d.revision));
        if let Some(ocr) = &d.ocr {
            inbox::reading_status(ui, ocr);
            if ocr.detected_kind.is_some_and(|kind| kind != d.kind) {
                ui.colored_label(ui.visuals().warn_fg_color,tr("Detected type differs from the selected type. Check the original before approving."));
            }
            ui.small(tr(
                "Compare every suggestion with the original. Dates use YYYY-MM-DD.",
            ));
        }
        let editable = d.status == ReviewStatus::Review;
        ui.add_enabled_ui(editable && !self.busy, |ui| {
            let template = self
                .snapshot
                .templates
                .iter()
                .find(|t| t.id == d.template_id);
            if d.kind == DocumentKind::ZReport {
                ui.label(tr("Device serial"));
                self.dirty |= ui.text_edit_singleline(&mut d.device_serial).changed();
                ui.weak(tr(
                    "Confirm the device serial on the source before checking the sequence.",
                ));
            }
            for (key, field) in &mut d.fields {
                let label = if key == "document_number" && d.kind == DocumentKind::ZReport {
                    tr("Z number").into()
                } else {
                    template
                        .and_then(|t| t.fields.get(key))
                        .cloned()
                        .unwrap_or_else(|| key.clone())
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(if template.is_some_and(|t| t.builtin) {
                        tr(&label)
                    } else {
                        &label
                    });
                    if let Some(item) = d
                        .ocr
                        .as_ref()
                        .and_then(|o| o.candidates.iter().find(|s| &s.field == key))
                    {
                        inbox::confidence(ui, item);
                        ui.small(local_format!(
                            "{} · line {}",
                            "{} · satır {}",
                            item.value,
                            item.line
                        ))
                        .on_hover_text(&item.evidence);
                        if field.needs_review
                            && !field.text().is_empty()
                            && ui.small_button(tr("Verified")).clicked()
                        {
                            field.needs_review = false;
                            self.dirty = true;
                            self.ack.remove(key);
                        }
                    }
                });
                if key == "direction" {
                    ui.weak(tr(field.text()));
                    continue;
                }
                let (changed, focused, region) = edit_field(ui, field);
                self.dirty |= changed;
                if focused {
                    self.selected_region = region;
                }
            }
            ui.separator();
            ui.heading(tr("Taxes"));
            if let Some(tax) = d
                .ocr
                .as_ref()
                .and_then(|o| o.candidates.iter().find(|s| s.field == "tax_total"))
            {
                inbox::confidence(ui, tax);
                ui.label(local_format!(
                    "VAT suggestion {} · line {}. Enter individual tax rows below.",
                    "KDV önerisi {} · satır {}. Vergi satırlarını ayrı ayrı gir.",
                    tax.value,
                    tax.line
                ))
                .on_hover_text(&tax.evidence);
            }
            self.dirty |= ui
                .checkbox(
                    &mut d.merge_taxes,
                    tr("Merge same-type, same-rate rows in export"),
                )
                .changed();
            ui.label(tr(
                "Edit original source rows below; changing the merge view never discards them.",
            ));
            let mut remove = None;
            for (i, tax) in d.taxes.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(local_format!("Row {}", "Satır {}", i + 1));
                        if ui.button(tr("Remove row")).clicked() {
                            remove = Some(i);
                            self.dirty = true;
                        }
                    });
                    for (label, field) in [
                        (tr("Tax type"), &mut tax.tax_type),
                        (tr("Rate"), &mut tax.rate),
                        (tr("Base"), &mut tax.base),
                        (tr("Amount"), &mut tax.amount),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(label);
                            let (changed, focused, region) = edit_field(ui, field);
                            self.dirty |= changed;
                            if focused {
                                self.selected_region = region;
                            }
                        });
                    }
                    ui.separator();
                });
            }
            if let Some(i) = remove {
                d.taxes.remove(i);
            }
            if ui.button(tr("Add tax row")).clicked() {
                d.taxes.push(TaxRow {
                    tax_type: Field::new(None),
                    rate: Field::new(None),
                    base: Field::new(None),
                    amount: Field::new(None),
                });
                self.dirty = true;
            }
            if d.merge_taxes {
                match d.tax_view() {
                    Ok(rows) => {
                        ui.label(local_format!(
                            "Merged export contains {} tax rows",
                            "Birleştirmeden sonra {} vergi satırı",
                            rows.len()
                        ));
                        for tax in rows {
                            ui.label(local_format!(
                                "{} · {}% · base {} · tax {}",
                                "{} · %{} · matrah {} · vergi {}",
                                tax.tax_type.text(),
                                tax.rate.text(),
                                tax.base.text(),
                                tax.amount.text()
                            ));
                        }
                    }
                    Err(e) => {
                        ui.colored_label(egui::Color32::RED, e.to_string());
                    }
                }
            }
        });
        if editable {
            ui.separator();
            for issue in d.issues() {
                if issue.acknowledgeable {
                    let mut accepted = self.ack.contains(&issue.path);
                    if ui
                        .checkbox(
                            &mut accepted,
                            local_format!(
                                "Acknowledge {}: {}",
                                "{} için uyarıyı kabul et · {}",
                                tr(&issue.path),
                                tr(&issue.message)
                            ),
                        )
                        .changed()
                    {
                        if accepted {
                            self.ack.insert(issue.path);
                        } else {
                            self.ack.remove(&issue.path);
                        }
                    }
                } else {
                    ui.colored_label(
                        egui::Color32::RED,
                        format!("{}: {}", tr(&issue.path), tr(&issue.message)),
                    );
                }
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!self.busy, egui::Button::new(tr("Save corrections")))
                    .clicked()
                {
                    self.send(Job::Review(d.clone()));
                }
                if ui
                    .add_enabled(
                        !self.busy,
                        egui::Button::new(tr("Save and approve this document")),
                    )
                    .clicked()
                {
                    self.send(Job::Approve(d.clone(), self.ack.iter().cloned().collect()));
                }
            });
        } else {
            ui.label(tr("Approved"));
            if ui
                .add_enabled(!self.busy, egui::Button::new(tr("Send back to review")))
                .clicked()
            {
                self.send(Job::Reopen(d.id.clone(), d.revision));
            }
        }
        if ui
            .add_enabled(
                !self.busy && self.batch.guard.is_none() && self.recovery.is_none(),
                egui::Button::new(tr("Delete this document")),
            )
            .clicked()
        {
            self.delete_confirmation = Some((d.id.clone(), d.revision));
        }
        if let Some(region) = &self.selected_region
            && region.page != self.preview_page
            && !self.busy
        {
            self.preview_page = region.page;
            self.preview = None;
            self.send(Job::Preview {
                id: d.id.clone(),
                page: self.preview_page,
            });
        }
        self.editing = Some(d);
    }
    fn approved(&mut self, ui: &mut egui::Ui) {
        ui.heading(tr("Approved documents"));
        let docs: Vec<_> = self
            .snapshot
            .documents
            .iter()
            .filter(|d| d.profile_id == self.profile && d.status == ReviewStatus::Approved)
            .cloned()
            .collect();
        self.selected.retain(|id| docs.iter().any(|d| d.id == *id));
        ui.horizontal(|ui| {
            if ui.button(tr("Select all")).clicked() {
                self.selected = docs.iter().map(|d| d.id.clone()).collect();
            }
            if ui.button(tr("Clear selection")).clicked() {
                self.selected.clear();
            }
        });
        for d in docs {
            ui.horizontal(|ui| {
                let mut selected = self.selected.contains(&d.id);
                if ui
                    .checkbox(
                        &mut selected,
                        format!("{} · {}", d.file_name, d.value("gross_total")),
                    )
                    .changed()
                {
                    if selected {
                        self.selected.insert(d.id.clone());
                    } else {
                        self.selected.remove(&d.id);
                    }
                }
                if ui
                    .add_enabled(!self.busy, egui::Button::new(tr("View")))
                    .clicked()
                {
                    self.open_review(d.clone());
                }
                if ui
                    .add_enabled(!self.busy, egui::Button::new(tr("Back to review")))
                    .clicked()
                {
                    self.send(Job::Reopen(d.id.clone(), d.revision));
                }
                if ui
                    .add_enabled(
                        !self.busy && self.batch.guard.is_none() && self.recovery.is_none(),
                        egui::Button::new(tr("Delete")),
                    )
                    .clicked()
                {
                    self.delete_confirmation = Some((d.id, d.revision));
                }
            });
        }
        ui.separator();
        if ui
            .add_enabled(
                !self.busy && !self.selected.is_empty(),
                egui::Button::new(local_format!(
                    "Export selected ({})",
                    "Seçilenleri aktar ({})",
                    self.snapshot.settings.default_export
                )),
            )
            .clicked()
            && let Ok(format) = self.snapshot.settings.default_export.parse()
        {
            self.send(Job::Export {
                ids: self.selected.iter().cloned().collect(),
                format,
            });
        }
        ui.horizontal(|ui| {
            for (name, format) in [
                (tr("Export Excel"), ExportFormat::Xlsx),
                (tr("Export CSV"), ExportFormat::Csv),
                (tr("Export JSON"), ExportFormat::Json),
            ] {
                if ui
                    .add_enabled(
                        !self.busy && !self.selected.is_empty(),
                        egui::Button::new(name),
                    )
                    .clicked()
                {
                    self.send(Job::Export {
                        ids: self.selected.iter().cloned().collect(),
                        format,
                    });
                }
            }
        });
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.heading(tr("Settings / About"));
        ui.horizontal(|ui| {
            ui.label(tr("Provider protocol"));
            ui.selectable_value(
                &mut self.settings.endpoint.protocol,
                fatrocu_core::inference::Protocol::OpenAiCompatible,
                tr("OpenAI compatible"),
            );
            ui.selectable_value(
                &mut self.settings.endpoint.protocol,
                fatrocu_core::inference::Protocol::Anthropic,
                "Claude Messages",
            );
        });
        ui.label(tr("Fatrocu 3.1 · local document workspace"));
        egui::CollapsingHeader::new(tr("Taxpayer profiles"))
            .default_open(true)
            .show(ui, |ui| {
                ui.label(tr("Legal name"));
                ui.text_edit_singleline(&mut self.profile_name);
                ui.label("VKN/TCKN");
                ui.text_edit_singleline(&mut self.profile_tax_id);
                if ui
                    .add_enabled(!self.busy, egui::Button::new(tr("Create taxpayer")))
                    .clicked()
                {
                    self.send(Job::Profile {
                        name: self.profile_name.clone(),
                        tax_id: self.profile_tax_id.clone(),
                    });
                }
                for p in self.snapshot.profiles.clone() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{} · {}", p.legal_name, p.tax_id));
                        if ui
                            .add_enabled(
                                !self.dirty && !self.busy && self.pending_files.is_none(),
                                egui::Button::new(tr("Select")),
                            )
                            .clicked()
                        {
                            self.switch_profile(p.id.clone());
                        }
                        if ui
                            .add_enabled(
                                !self.busy,
                                egui::Button::new(tr("Rename using name above")),
                            )
                            .clicked()
                        {
                            self.send(Job::RenameProfile {
                                id: p.id.clone(),
                                name: self.profile_name.clone(),
                            });
                        }
                        if ui
                            .add_enabled(
                                self.can_import(),
                                egui::Button::new(tr("Delete unused profile")),
                            )
                            .clicked()
                        {
                            self.send(Job::DeleteProfile(p.id));
                        }
                    });
                }
            });
        ui.separator();
        ui.small(tr("For local models, start your provider separately. Save its URL and model ID before testing."));
        ui.label(tr("Model API endpoint (HTTP/OpenAI compatible)"));
        ui.text_edit_singleline(&mut self.settings.endpoint.url);
        ui.label(tr("Model ID"));
        ui.text_edit_singleline(&mut self.settings.endpoint.model);
        let mut key = self
            .settings
            .endpoint
            .api_key_env
            .clone()
            .unwrap_or_default();
        ui.label(tr(
            "Credential environment variable name (leave blank for local use)",
        ));
        if ui.text_edit_singleline(&mut key).changed() {
            self.settings.endpoint.api_key_env = if key.is_empty() { None } else { Some(key) };
        }
        if self.settings.endpoint.is_remote() {
            ui.colored_label(
                egui::Color32::from_rgb(200, 100, 20),
                language::disclosure(&self.settings.endpoint),
            );
        }
        egui::ComboBox::from_label(tr("Default export"))
            .selected_text(&self.settings.default_export)
            .show_ui(ui, |ui| {
                for format in ["xlsx", "csv", "json"] {
                    ui.selectable_value(&mut self.settings.default_export, format.into(), format);
                }
            });
        ui.checkbox(
            &mut self.settings.telemetry_enabled,
            tr("Enable local telemetry preference"),
        );
        ui.label(tr("Telemetry package collection is pending the contents/deletion policy decision. No package is collected, uploaded or deleted."));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.busy, egui::Button::new(tr("Save settings")))
                .clicked()
            {
                self.send(Job::Settings(self.settings.clone()));
            }
            if ui
                .add_enabled(!self.busy, egui::Button::new(tr("Check saved endpoint")))
                .clicked()
            {
                self.send(Job::ConnectionCheck);
            }
            if ui
                .add_enabled(!self.busy, egui::Button::new(tr("Back up local data")))
                .clicked()
            {
                self.send(Job::Backup);
            }
        });
        ui.collapsing(tr("Custom template editor"), |ui| {
            ui.label(tr(
                "Start from a built-in family and add named scalar fields.",
            ));
            ui.horizontal(|ui| {
                for kind in [DocumentKind::EArchive, DocumentKind::ZReport] {
                    if ui
                        .selectable_label(self.template_draft.family == kind, language::kind(kind))
                        .clicked()
                    {
                        self.template_draft = Template::builtin(kind);
                        self.template_draft.builtin = false;
                        self.template_draft.id = "custom_template".into();
                        self.template_draft.name = tr("Custom template").into();
                    }
                }
            });
            ui.label(tr("Template ID"));
            ui.text_edit_singleline(&mut self.template_draft.id);
            ui.label(tr("Template name"));
            ui.text_edit_singleline(&mut self.template_draft.name);
            for (key, label) in &mut self.template_draft.fields {
                ui.horizontal(|ui| {
                    ui.label(key);
                    ui.text_edit_singleline(label);
                });
            }
            ui.label(tr("New field key / label"));
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.new_key);
                ui.text_edit_singleline(&mut self.new_label);
                if ui.button(tr("Add field")).clicked() {
                    self.template_draft
                        .fields
                        .insert(self.new_key.clone(), self.new_label.clone());
                    self.new_key.clear();
                    self.new_label.clear();
                }
            });
            if ui
                .add_enabled(
                    self.can_import(),
                    egui::Button::new(tr("Save custom template")),
                )
                .clicked()
            {
                self.send(Job::Template(self.template_draft.clone()));
            }
        });
        if !cfg!(windows) {
            return;
        }
        ui.separator();
        if ui
            .add_enabled(!self.busy, egui::Button::new(tr("Check for updates")))
            .clicked()
        {
            self.send(Job::CheckUpdate);
        }
        if let Some(release) = self.release.clone() {
            ui.label(local_format!(
                "New stable release: {}",
                "Yeni kararlı sürüm · {}",
                release.tag_name
            ));
            ui.label(release.body.clone().unwrap_or_default());
            if ui
                .add_enabled(self.can_import(), egui::Button::new(tr("Update")))
                .clicked()
            {
                self.send(Job::InstallUpdate(release));
            }
        }
    }
}
fn edit_field(ui: &mut egui::Ui, field: &mut Field) -> (bool, bool, Option<Region>) {
    let mut value = field.text().to_owned();
    let response = ui.add(egui::TextEdit::singleline(&mut value).desired_width(280.0));
    let changed = response.changed();
    if changed {
        field.value = if value.trim().is_empty() {
            None
        } else {
            Some(value)
        };
        field.needs_review = field.value.is_none();
    }
    let region = if response.has_focus() || response.clicked() {
        field.source.clone()
    } else {
        None
    };
    (changed, response.has_focus() || response.clicked(), region)
}
impl eframe::App for App {
    // eframe skips UI passes while hidden, but still runs logic on worker wakeups.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.events(ctx);
        self.agent.poll(&self.root, &self.snapshot.profiles);
        self.account.poll();
        self.batch.advance();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.navigation(ui);
        egui::Panel::bottom("status").show(ui, |ui| {
            self.recovery_bar(ui);
            self.batch.show(ui);
            ui.horizontal_wrapped(|ui| {
                ui.small(tr(&self.status));
                if self.release.is_some() {
                    ui.label(tr("Update available in Settings"));
                }
            });
            if !self.error.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, tr(&self.error));
            }
        });
        if self.page == Page::Review && self.editing.is_some() {
            egui::Panel::left("source")
                .default_size(480.0)
                .frame(egui::Frame::new().inner_margin(15))
                .resizable(true)
                .show(ui, |ui| self.source_panel(ui));
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(24),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(std::mem::discriminant(&self.page))
                    .show(ui, |ui| match self.page {
                        Page::Dashboard => self.dashboard(ui),
                        Page::Reconcile => self.reconciliation(ui),
                        Page::Review => self.review(ui),
                        Page::Agent => self.assistant(ui),
                        Page::Approved => self.approved(ui),
                        Page::Settings => self.settings(ui),
                    });
            });
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_owned())
                .collect::<Vec<_>>()
        });
        if !dropped.is_empty() {
            if !self.can_import() {
                self.error = "Wait for the current operation before dropping files.".into();
            } else {
                if self.page == Page::Reconcile
                    && dropped.len() == 1
                    && dropped[0]
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("csv"))
                {
                    self.send(Job::Ledger(
                        self.profile.clone(),
                        dropped.into_iter().next(),
                    ));
                } else {
                    self.import(dropped);
                }
            }
        }
        if self.pending_files.is_some() {
            egui::Modal::new(egui::Id::unique("remote-transfer")).show(&ctx, |ui| {
                ui.heading(tr("External document transfer"));
                if let Some(p) = self.snapshot.profiles.iter().find(|p| p.id == self.profile) {
                    ui.strong(format!(
                        "{} · {} · {}",
                        p.legal_name,
                        p.tax_id,
                        self.pending_files.as_ref().unwrap().len()
                    ));
                }
                ui.set_max_width(500.0);
                if let Some(endpoint) = &self.consent_endpoint {
                    ui.label(language::disclosure(endpoint));
                }
                ui.horizontal(|ui| {
                    if ui.button(tr("Send these documents")).clicked()
                        && let (Some(files), Some(endpoint)) =
                            (self.pending_files.take(), self.consent_endpoint.take())
                    {
                        self.import_with(files, endpoint, true, None);
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        self.pending_files = None;
                        self.consent_endpoint = None;
                    }
                });
            });
        }
        if let Some(document) = self.pending_review.clone() {
            egui::Window::new(tr("Unsaved corrections"))
                .collapsible(false)
                .show(&ctx, |ui| {
                    ui.label(tr(
                        "Save your corrections before switching, or discard the unsaved changes.",
                    ));
                    if ui.button(tr("Keep editing")).clicked() {
                        self.page = Page::Review;
                        self.pending_review = None;
                    }
                    if ui.button(tr("Discard changes and open document")).clicked() {
                        self.dirty = false;
                        self.pending_review = None;
                        self.open_review(document);
                    }
                });
        }
        if let Some((id, revision)) = self.delete_confirmation.clone() {
            egui::Modal::new(egui::Id::unique("delete-record")).show(&ctx, |ui| {
                ui.heading(tr("Delete document permanently?"));
                if let Some(d) = self.snapshot.documents.iter().find(|d| d.id == id) {
                    ui.strong(format!("{} · {}", d.file_name, d.value("document_number")));
                }
                ui.label(tr(
                    "This deletes the retained original and work record from this device.",
                ));
                ui.horizontal(|ui| {
                    if ui.button(tr("Delete original and record")).clicked() {
                        self.send(Job::Delete(id.clone(), revision));
                        self.delete_confirmation = None;
                        self.selected.remove(&id);
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        self.delete_confirmation = None;
                    }
                });
            });
        }
    }
}

fn refresh_settings(draft: &mut Settings, previous: &Settings, incoming: &Settings) {
    // A preview or a connection check also sends a full snapshot. Only
    // replace the form when the persisted configuration actually changed.
    let old = &previous.endpoint;
    let new = &incoming.endpoint;
    if old.url != new.url
        || old.protocol != new.protocol
        || old.model != new.model
        || old.api_key_env != new.api_key_env
        || previous.default_export != incoming.default_export
        || previous.telemetry_enabled != incoming.telemetry_enabled
    {
        *draft = incoming.clone();
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;

    #[test]
    fn unrelated_snapshot_keeps_unsaved_settings_local() {
        let saved = Settings::default();
        let mut draft = saved.clone();
        draft.default_export = "csv".into();
        draft.endpoint.model = "unsaved-model".into();
        refresh_settings(&mut draft, &saved, &saved);
        assert_eq!(draft.default_export, "csv");
        assert_eq!(draft.endpoint.model, "unsaved-model");
        assert_ne!(saved.endpoint.model, draft.endpoint.model);
    }

    #[test]
    fn actual_saved_settings_changes_refresh_the_form() {
        let previous = Settings::default();
        let mut draft = previous.clone();
        let mut incoming = previous.clone();
        incoming.endpoint.api_key_env = Some("SYNTHETIC_KEY_NAME".into());
        refresh_settings(&mut draft, &previous, &incoming);
        assert_eq!(draft.endpoint.api_key_env, incoming.endpoint.api_key_env);
        let mut next = incoming.clone();
        next.telemetry_enabled = !incoming.telemetry_enabled;
        refresh_settings(&mut draft, &incoming, &next);
        assert_eq!(draft.telemetry_enabled, next.telemetry_enabled);
    }
}
