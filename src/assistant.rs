use crate::{App, design, language, tr};
use eframe::egui;
use fatrocu_core::{
    agent::{self, Planner, Request, Run, Tool},
    reconciliation::current_month,
    workspace::{self, Inventory, Notebook},
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

enum Reply {
    Checks(Run),
    Text(String),
    Folder(Inventory),
}
#[derive(Default, Clone, Copy, PartialEq)]
enum Mode {
    #[default]
    Local,
    Endpoint,
    Plan,
    Chat,
}
struct Pending {
    cancel: Arc<AtomicBool>,
    rx: mpsc::Receiver<Result<Reply, String>>,
}

#[derive(Default)]
pub struct State {
    request: Request,
    attach: bool,
    mode: Mode,
    consent: bool,
    previous_chat: bool,
    include_previous: bool,
    pending: Option<Pending>,
    result: Option<Run>,
    error: String,
    limit: usize,
    scope: String,
    messages: Vec<(String, String)>,
    question: String,
    skills: Vec<(String, String)>,
    skill_name: String,
    folder: Option<PathBuf>,
}

impl State {
    pub fn invalidate(&mut self) {
        if let Some(job) = self.pending.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.folder = None;
        self.result = None;
        self.error.clear();
        self.consent = false;
        self.previous_chat = false;
        self.include_previous = false;
        self.attach = false;
        self.request.allow_draft = false;
        self.request.allow_preview = false;
    }
    fn switch(&mut self, root: &Path) {
        self.request.profiles.sort();
        let scope = serde_json::to_string(&(&self.request.month, &self.request.profiles)).unwrap();
        if scope == self.scope {
            return;
        }
        self.invalidate();
        self.request.task.clear();
        self.scope = scope;
        self.messages.clear();
        self.skills.clear();
        match Notebook::open(root).and_then(|n| Ok((n.history(&self.scope)?, n.skills()?))) {
            Ok((history, skills)) => {
                self.messages = history;
                self.skills = skills;
            }
            Err(e) => self.error = e.to_string(),
        }
    }
    pub fn poll(&mut self, root: &Path, profiles: &[fatrocu_core::model::Profile]) {
        let Some(job) = &self.pending else { return };
        match job.rx.try_recv() {
            Ok(Ok(reply)) => {
                let answer = match reply {
                    Reply::Text(t) => {
                        self.previous_chat = true;
                        t
                    }
                    Reply::Checks(run) => {
                        let t = run
                            .reports
                            .iter()
                            .map(|r| {
                                let who = profiles
                                    .iter()
                                    .find(|p| p.id == r.profile_id)
                                    .map_or("?", |p| p.legal_name.as_str());
                                let counts = r
                                    .steps
                                    .iter()
                                    .map(|s| format!("{} {}", name(s.tool), s.count))
                                    .collect::<Vec<_>>()
                                    .join("  ·  ");
                                format!("{who}  ·  {counts}")
                            })
                            .collect::<Vec<_>>()
                            .join("\n");
                        self.result = Some(run);
                        t
                    }
                    Reply::Folder(f) => format!(
                        "{} {}  ·  {} {}\n{}\n{}",
                        tr("Documents"),
                        f.names.len(),
                        tr("Duplicates"),
                        f.duplicates,
                        f.backup.display(),
                        f.names.join("\n")
                    ),
                };
                let q = std::mem::take(&mut self.question);
                if let Err(e) =
                    Notebook::open(root).and_then(|n| n.record(&self.scope, &q, &answer))
                {
                    self.error = e.to_string();
                }
                self.messages.push((q, answer));
                if self.messages.len() > 30 {
                    self.messages.remove(0);
                }
                self.request.task.clear();
            }
            Ok(Err(e)) => self.error = e,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => self.error = "Task stopped".into(),
        }
        self.pending = None;
    }
}
fn name(tool: Tool) -> &'static str {
    use Tool::*;
    tr(match tool {
        ListDocuments => "Documents",
        InspectDocument => "Unreadable receipts",
        FindDuplicates => "Duplicates",
        SearchAccountingRecords => "Ledger",
        CheckZReportSequence => "Z findings",
        PrepareImport => "Approved preview",
        DraftClientMessage => "Drafts",
    })
}
const DEFAULT_TASK: &str = "Check Z reports and unreadable receipts";

impl App {
    pub fn assistant(&mut self, ui: &mut egui::Ui) {
        let a = &mut self.agent;
        let profiles = &self.snapshot.profiles;
        let endpoint = &self.snapshot.settings.endpoint;
        ui.horizontal_wrapped(|ui| {
            ui.heading(tr("Assistant"));
            self.account.show(ui, &self.root);
        });
        ui.small(tr("Saved records only. Check undated documents separately. Z gaps are estimates between readings on the same device."));
        if profiles.is_empty() {
            ui.label(tr(
                "Create and select a taxpayer profile before importing documents.",
            ));
            return;
        }
        if a.request.month.is_empty() && a.limit == 0 {
            a.request.month = current_month();
            if profiles.iter().any(|p| p.id == self.profile) {
                a.request.profiles.push(self.profile.clone());
            }
            a.limit = 30;
        }
        ui.add_space(12.);
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Month"));
            ui.add(egui::TextEdit::singleline(&mut a.request.month).desired_width(82.))
                .changed();
            for p in profiles {
                let mut on = a.request.profiles.contains(&p.id);
                if ui
                    .checkbox(&mut on, format!("{} · {}", p.legal_name, p.tax_id))
                    .changed()
                {
                    if on {
                        a.request.profiles.push(p.id.clone())
                    } else {
                        a.request.profiles.retain(|id| id != &p.id)
                    }
                }
            }
        });
        a.switch(&self.root);
        if self.account.session.is_none() && matches!(a.mode, Mode::Chat | Mode::Plan) {
            a.mode = Mode::Local;
            a.invalidate();
        }
        let ledger = match a.request.profiles.as_slice() {
            [id] => self.matching.ledger_for(id),
            _ => None,
        };
        if !a.messages.is_empty() {
            egui::ScrollArea::vertical()
                .max_height(230.)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for (q, r) in &a.messages {
                        ui.horizontal_wrapped(|ui| {
                            ui.weak(tr("You"));
                            ui.label(q);
                        });
                        egui::Frame::new()
                            .inner_margin(10)
                            .corner_radius(10)
                            .fill(ui.visuals().faint_bg_color)
                            .show(ui, |ui| {
                                ui.label(r);
                            });
                    }
                });
        }
        if a.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(&a.question);
                if ui.button(tr("Cancel")).clicked() {
                    a.invalidate();
                }
            });
            return;
        }
        let prev = a.mode;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut a.mode, Mode::Local, tr("Offline"));
            if self.account.session.is_some() {
                ui.selectable_value(&mut a.mode, Mode::Chat, tr("ChatGPT chat"));
                ui.selectable_value(&mut a.mode, Mode::Plan, tr("ChatGPT checks"));
            }
            ui.selectable_value(&mut a.mode, Mode::Endpoint, tr("Model planner"));
        });
        if prev != a.mode {
            a.invalidate();
        }
        let mut send = false;
        let mut inspect = false;
        design::card().show(ui,|ui|{
            ui.set_width(ui.available_width());
            let input=ui.add(egui::TextEdit::singleline(&mut a.request.task).hint_text(tr("Write a message")).desired_width(f32::INFINITY).char_limit(2048));
            if input.changed(){a.consent=false;a.folder=None;}
            if a.mode!=Mode::Chat{
                ui.horizontal_wrapped(|ui|{
                    for task in [DEFAULT_TASK,"List documents","Find duplicates","Check ledger","Prepare import preview"]{
                        if ui.small_button(tr(task)).clicked(){a.invalidate();a.request.task=tr(task).into();}
                    }
                });
                ui.horizontal_wrapped(|ui|{
                    if let Some((file,_))=ledger{ui.checkbox(&mut a.attach,format!("CSV · {file}"));}
                    ui.checkbox(&mut a.request.allow_draft,tr("Include drafts"));
                    ui.checkbox(&mut a.request.allow_preview,tr("Allow preview"));
                });
            }
            if a.mode==Mode::Endpoint{ui.label(format!("{} · {}",endpoint.url,endpoint.model));}
            let remote=matches!(a.mode,Mode::Plan|Mode::Chat)||(a.mode==Mode::Endpoint&&endpoint.is_remote());
            if remote{
                ui.small(tr("Only task text and allowed tools are shared. Keep personal data out."));
                if a.mode==Mode::Chat && a.previous_chat && ui.checkbox(&mut a.include_previous,tr("Include the last chat question and answer")).changed(){a.consent=false;}
                ui.checkbox(&mut a.consent,tr("Allow this request once"));
            }
            ui.horizontal_wrapped(|ui|{
                let enabled=!a.request.profiles.is_empty() && (!remote||a.consent)&&!a.request.task.trim().is_empty()&&a.folder.is_none();
                send=ui.add_enabled(enabled,design::primary(tr("Send"))).clicked() || (enabled&&input.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)));
                if ui.add_enabled(a.request.profiles.len()==1,egui::Button::new(tr("Back up and inspect folder"))).clicked(){
                    a.invalidate();a.mode=Mode::Local;a.folder=rfd::FileDialog::new().pick_folder();
                }
                if !a.messages.is_empty()&&ui.small_button(tr("Clear history")).clicked(){
                    match Notebook::open(&self.root).and_then(|n|n.clear(&a.scope)){
                        Ok(())=>{a.invalidate();a.messages.clear();}
                        Err(e)=>a.error=e.to_string()
                    }
                }
            });
            if let Some(path)=&a.folder{
                ui.label(path.display().to_string());
                ui.small(tr("This folder only. Verify a local SQLite or ZIP backup before listing documents."));
                ui.horizontal(|ui|{
                    inspect=ui.button(tr("Allow once")).clicked();
                    if ui.button(tr("Cancel")).clicked(){a.folder=None;}
                });
            }
        });
        ui.collapsing(tr("Skills"), |ui| {
            ui.small(tr(
                "Save a local check as a shortcut. Permissions are requested each time.",
            ));
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut a.skill_name)
                        .hint_text(tr("Skill name"))
                        .char_limit(64),
                );
                if ui
                    .add_enabled(
                        a.mode == Mode::Local && !a.request.task.trim().is_empty(),
                        egui::Button::new(tr("Save check")),
                    )
                    .clicked()
                {
                    match Notebook::open(&self.root).and_then(|n| {
                        n.add(&a.skill_name, &a.request.task)?;
                        n.skills()
                    }) {
                        Ok(rows) => {
                            a.skills = rows;
                            a.skill_name.clear();
                            a.error.clear();
                        }
                        Err(e) => a.error = e.to_string(),
                    }
                }
            });
            let mut remove = None;
            for (i, (label, task)) in a.skills.clone().into_iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(label).clicked() {
                        a.invalidate();
                        a.mode = Mode::Local;
                        a.request.task = task.clone();
                    }
                    ui.small(task);
                    if ui.small_button(tr("Remove")).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                match Notebook::open(&self.root).and_then(|n| n.remove(&a.skills[i].0)) {
                    Ok(()) => {
                        a.skills.remove(i);
                    }
                    Err(e) => a.error = e.to_string(),
                }
            }
        });
        if send || inspect {
            let mut req = a.request.clone();
            req.english = !language::turkish();
            let folder = a.folder.take();
            a.question = if inspect {
                tr("Back up and inspect folder").into()
            } else {
                req.task.clone()
            };
            let mode = a.mode;
            if mode == Mode::Chat
                && a.previous_chat
                && a.include_previous
                && let Some((q, r)) = a.messages.last()
            {
                req.task = format!("User: {q}\nAssistant: {r}\nUser: {}", req.task);
            }
            if req.allow_draft && mode != Mode::Chat {
                req.task.push_str(". Draft message");
            }
            let root = self.root.clone();
            let account = self.account.session.clone();
            let index = self.account.selected;
            let model = (mode == Mode::Endpoint).then(|| (endpoint.clone(), a.consent));
            let csv = ledger.filter(|_| a.attach).map(|(_, l)| l.clone());
            let selected: Vec<_> = profiles
                .iter()
                .filter(|p| req.profiles.contains(&p.id))
                .cloned()
                .collect();
            let docs: Vec<_> = self
                .snapshot
                .documents
                .iter()
                .filter(|d| {
                    mode != Mode::Chat
                        && !inspect
                        && req.profiles.contains(&d.profile_id)
                        && d.value("date").starts_with(&req.month)
                })
                .cloned()
                .collect();
            a.invalidate();
            a.limit = 30;
            let flag = Arc::new(AtomicBool::new(false));
            let cancel = flag.clone();
            let (tx, rx) = mpsc::channel();
            let ctx = ui.ctx().clone();
            match std::thread::Builder::new().spawn(move || {
                let result = if let Some(dir) = folder {
                    workspace::inventory(&root, &req.profiles[0], &dir, &flag).map(Reply::Folder)
                } else if mode == Mode::Chat {
                    account
                        .as_ref()
                        .unwrap()
                        .respond(index, &req.task)
                        .map(Reply::Text)
                } else {
                    let planner = if mode == Mode::Plan {
                        Some(Planner::ChatGPT(account.as_ref().unwrap(), index))
                    } else {
                        model.as_ref().map(|(m, c)| Planner::Endpoint(m, *c))
                    };
                    agent::run_planned(&req, &selected, &docs, csv.as_deref(), planner, &flag)
                        .map(Reply::Checks)
                };
                let _ = tx.send(result.map_err(|e| e.to_string()));
                ctx.request_repaint();
            }) {
                Ok(_) => a.pending = Some(Pending { cancel, rx }),
                Err(_) => a.error = "Task stopped".into(),
            }
        }
        if !a.error.is_empty() {
            ui.colored_label(ui.visuals().warn_fg_color, tr(&a.error));
        }
        let Some(run) = &mut a.result else { return };
        let mut open = None;
        for report in &mut run.reports {
            let Some(p) = profiles.iter().find(|p| p.id == report.profile_id) else {
                continue;
            };
            ui.add_space(12.);
            ui.push_id(&p.id, |ui| {
                design::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.strong(format!(
                        "{}  ·  {}  ·  {}",
                        p.legal_name, p.tax_id, run.month
                    ));
                    ui.small(
                        report
                            .steps
                            .iter()
                            .map(|s| format!("{} {}", name(s.tool), s.count))
                            .collect::<Vec<_>>()
                            .join("   ·   "),
                    );
                    if report.findings.is_empty() {
                        let has_docs = self.snapshot.documents.iter().any(|d| {
                            d.profile_id == p.id
                                && d.value("date").get(..7) == Some(run.month.as_str())
                        });
                        ui.label(tr(if has_docs {
                            "No findings for these checks."
                        } else {
                            "No saved documents for this month."
                        }));
                    }
                    for f in report.findings.iter().take(a.limit) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(tr(f.label));
                            if !f.detail.is_empty() {
                                ui.label(&f.detail);
                            }
                            for line in &f.ledger_lines {
                                ui.small(format!("CSV #{line}"));
                            }
                            for s in &f.sources {
                                if ui
                                    .add_enabled(
                                        !self.busy,
                                        egui::Button::new(format!(
                                            "{} · {} · #{}",
                                            language::kind(s.kind),
                                            s.date,
                                            s.number
                                        )),
                                    )
                                    .on_hover_text(format!("{} · v{}", s.id, s.revision))
                                    .clicked()
                                {
                                    open = self
                                        .snapshot
                                        .documents
                                        .iter()
                                        .find(|d| {
                                            d.profile_id == p.id
                                                && d.id == s.id
                                                && d.revision == s.revision
                                                && d.value("date") == s.date
                                        })
                                        .cloned();
                                }
                            }
                        });
                    }
                    if report.findings.len() > a.limit && ui.button(tr("Show more")).clicked() {
                        a.limit += 30;
                    }
                    if let Some(text) = &mut report.draft {
                        ui.add_space(6.);
                        ui.small(tr("Editable draft only. Verify before sharing."));
                        ui.add(
                            egui::TextEdit::multiline(text)
                                .desired_rows(4)
                                .desired_width(f32::INFINITY),
                        );
                        if ui.button(tr("Copy draft")).clicked() {
                            ui.ctx().copy_text(text.clone());
                        }
                    }
                })
            });
        }
        if let Some(d) = open {
            self.open_review(d);
        }
    }
}

#[test]
fn cancelling_discards_late_work_and_grants() {
    let mut a = State::default();
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    a.pending = Some(Pending {
        cancel: cancel.clone(),
        rx,
    });
    a.previous_chat = true;
    a.include_previous = true;
    a.request.allow_draft = true;
    a.consent = true;
    a.invalidate();
    assert!(cancel.load(Ordering::Relaxed) && tx.send(Err("late".into())).is_err());
    assert!(
        !a.previous_chat
            && !a.include_previous
            && !a.consent
            && !a.request.allow_draft
            && a.result.is_none()
    );
}

#[test]
fn period_switch_isolates_history_and_folder_permission() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = State::default();
    a.request.month = "2026-12".into();
    a.request.profiles = vec!["one".into()];
    a.switch(dir.path());
    Notebook::open(dir.path())
        .unwrap()
        .record(&a.scope, "q", "a")
        .unwrap();
    a.request.task = "private".into();
    a.folder = Some(dir.path().into());
    a.request.month = "2026-11".into();
    a.switch(dir.path());
    assert!(a.messages.is_empty() && a.folder.is_none() && a.request.task.is_empty());
    a.request.month = "2026-12".into();
    a.switch(dir.path());
    assert_eq!(a.messages.len(), 1);
    assert!(!a.previous_chat);
}
