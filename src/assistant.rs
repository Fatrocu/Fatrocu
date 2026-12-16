use crate::{App, design, language, tr};
use eframe::egui;
use fatrocu_core::{
    agent::{self, Request, Run, Tool},
    reconciliation::current_month,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

struct Pending {
    cancel: Arc<AtomicBool>,
    rx: mpsc::Receiver<Result<Run, String>>,
}

#[derive(Default)]
pub struct State {
    request: Request,
    attach: bool,
    model: bool,
    consent: bool,
    pending: Option<Pending>,
    result: Option<Run>,
    error: String,
    limit: usize,
}

impl State {
    pub fn invalidate(&mut self) {
        if let Some(job) = self.pending.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.result = None;
        self.error.clear();
        self.consent = false;
        self.attach = false;
        self.request.allow_draft = false;
        self.request.allow_preview = false;
    }
    pub fn poll(&mut self) {
        let Some(job) = &self.pending else { return };
        match job.rx.try_recv() {
            Ok(Ok(run)) => self.result = Some(run),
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
        ui.heading(tr("Assistant"));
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
        let mut changed = false;
        ui.add_space(12.);
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Month"));
            changed |= ui
                .add(egui::TextEdit::singleline(&mut a.request.month).desired_width(82.))
                .changed();
            for p in profiles {
                let mut on = a.request.profiles.contains(&p.id);
                if ui
                    .checkbox(&mut on, format!("{} · {}", p.legal_name, p.tax_id))
                    .changed()
                {
                    changed = true;
                    if on {
                        a.request.profiles.push(p.id.clone())
                    } else {
                        a.request.profiles.retain(|id| id != &p.id)
                    }
                }
            }
        });
        ui.add_space(8.);
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut a.request.task)
                    .hint_text(tr(DEFAULT_TASK))
                    .desired_width(f32::INFINITY),
            )
            .changed();
        ui.horizontal_wrapped(|ui| {
            for task in [
                DEFAULT_TASK,
                "List documents",
                "Find duplicates",
                "Check ledger",
                "Prepare import preview",
            ] {
                if ui.small_button(tr(task)).clicked() {
                    a.request.task = tr(task).into();
                    changed = true;
                }
            }
        });
        if changed {
            a.invalidate();
        }
        let ledger = match a.request.profiles.as_slice() {
            [id] => self.matching.ledger_for(id),
            _ => None,
        };
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            if let Some((file, _)) = ledger {
                ui.checkbox(&mut a.attach, format!("CSV · {file}"));
            }
            ui.checkbox(&mut a.request.allow_draft, tr("Include drafts"));
            ui.checkbox(&mut a.request.allow_preview, tr("Allow preview"));
            if ui.checkbox(&mut a.model, tr("Use model planner")).changed() {
                a.consent = false;
            }
        });
        if a.model {
            ui.label(format!(
                "{} · {} · {}",
                endpoint.url,
                endpoint.model,
                tr("Only task text and allowed tools are shared. Keep personal data out.")
            ));
            if endpoint.is_remote() {
                ui.checkbox(&mut a.consent, tr("Allow remote planning once"));
            }
        }
        ui.add_space(6.);
        if a.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                if ui.button(tr("Cancel")).clicked() {
                    a.invalidate();
                }
            });
        } else if ui
            .add_enabled(
                !a.request.profiles.is_empty() && (!a.model || !endpoint.is_remote() || a.consent),
                design::primary(tr("Run checks")),
            )
            .clicked()
        {
            let mut req = a.request.clone();
            req.english = !language::turkish();
            if req.task.trim().is_empty() {
                req.task = tr(DEFAULT_TASK).into();
            }
            if req.allow_draft {
                req.task.push_str(". Draft message");
            }
            let model = a.model.then(|| (endpoint.clone(), a.consent));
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
                    req.profiles.contains(&d.profile_id) && d.value("date").starts_with(&req.month)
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
                let result = agent::run(
                    &req,
                    &selected,
                    &docs,
                    csv.as_deref(),
                    model.as_ref().map(|(m, c)| (m, *c)),
                    &flag,
                );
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
    a.request.allow_draft = true;
    a.consent = true;
    a.invalidate();
    assert!(cancel.load(Ordering::Relaxed) && tx.send(Err("late".into())).is_err());
    assert!(!a.consent && !a.request.allow_draft && a.result.is_none());
}
