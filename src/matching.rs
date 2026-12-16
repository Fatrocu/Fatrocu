use crate::{App, design, language, tr, worker::Job};
use eframe::egui;
use fatrocu_core::{
    model::{Document, Profile, ReviewStatus},
    reconciliation::*,
};
use std::sync::Arc;

struct Row {
    title: &'static str,
    detail: String,
    ids: Vec<String>,
    records: Vec<String>,
    matched: bool,
}
#[derive(Default)]
pub struct Workspace {
    owner: String,
    month: String,
    ledger: Option<(String, Arc<Ledger>)>,
    rows: Option<Vec<Row>>,
    draft: Option<String>,
    can_draft: bool,
    stale: bool,
    show_matched: bool,
    limit: usize,
}

impl Workspace {
    pub fn ledger_for(&self, id: &str) -> Option<&(String, Arc<Ledger>)> {
        self.ledger.as_ref().filter(|_| self.owner == id)
    }
    pub fn invalidate(&mut self) {
        self.stale = self.draft.is_some();
        self.rows = None;
        self.limit = 30;
    }
    pub fn set_ledger(&mut self, id: String, name: String, ledger: Ledger) {
        if self.owner != id {
            self.month = current_month();
        }
        self.owner = id;
        self.ledger = Some((name, Arc::new(ledger)));
        self.invalidate();
        self.draft = None;
    }
    fn refresh(&mut self, p: &Profile, docs: &[Document]) -> anyhow::Result<()> {
        use Status::*;
        let mut rows = vec![];
        for f in check_period(p, docs, Some(&self.month)) {
            if f.reason == Reason::DifferentTaxpayer {
                continue;
            }
            rows.push(Row {
                title: match f.reason {
                    Reason::ExactCopy => "Exact copy",
                    Reason::PossibleDuplicate => "Possible duplicate",
                    Reason::AmountMismatch => "Amount mismatch",
                    Reason::DifferentTaxpayer => unreachable!(),
                },
                detail: String::new(),
                ids: std::iter::once(f.document)
                    .chain(f.reference)
                    .map(|d| d.id.clone())
                    .collect(),
                records: vec![],
                matched: false,
            });
        }
        let report = compare(
            p,
            &self.month,
            docs,
            self.ledger.as_ref().map(|(_, l)| l.as_ref()),
        )?;
        self.can_draft = report
            .iter()
            .any(|g| matches!(g.status, MissingDocument | Gap));
        for g in report {
            let title = match g.status {
                Matched => "Matched",
                MissingDocument => "Document not found",
                MissingRecord => "Not in ledger",
                AmountMismatch => "Amount mismatch",
                CurrencyMismatch => "Currency mismatch",
                Ambiguous => "Multiple candidates",
                Incomplete => "Check missing fields",
                WrongTaxpayer => "Different taxpayer",
                IdentityConflict => "File and record disagree",
                Gap => "Possible Z gap",
                Reset => "Check counter reset",
            };
            let detail = if g.status == WrongTaxpayer {
                let d = g.documents[0];
                format!(
                    "VKN · {} / {} · {}",
                    d.value("seller_tax_id"),
                    d.value("buyer_tax_id"),
                    p.tax_id
                )
            } else {
                g.detail
            };
            rows.push(Row {
                title,
                detail,
                ids: g.documents.iter().map(|d| d.id.clone()).collect(),
                records: g
                    .records
                    .iter()
                    .map(|r| {
                        format!(
                            "CSV #{}   ·   {}   ·   {}   ·   {}   ·   {} {}   {}",
                            r.line, r.date, r.seller, r.number, r.gross, r.currency, r.device
                        )
                    })
                    .collect(),
                matched: g.status == Matched,
            });
        }
        self.rows = Some(rows);
        Ok(())
    }
}

impl App {
    pub fn reconciliation(&mut self, ui: &mut egui::Ui) {
        ui.heading(tr("Reconciliation"));
        let Some(p) = self.snapshot.profiles.iter().find(|p| p.id == self.profile) else {
            ui.label(tr("Choose a taxpayer to compare saved documents."));
            return;
        };
        let w = &mut self.matching;
        if w.owner != p.id {
            *w = Workspace {
                owner: p.id.clone(),
                month: current_month(),
                limit: 30,
                ..Default::default()
            };
        }
        let mut pick = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{} · {}", p.legal_name, p.tax_id));
            ui.label(tr("Month"));
            if ui
                .add(
                    egui::TextEdit::singleline(&mut w.month)
                        .desired_width(85.)
                        .hint_text("YYYY-MM"),
                )
                .changed()
            {
                w.invalidate();
                w.draft = None;
            }
            pick = ui
                .add_enabled(!self.busy, design::primary(tr("Open ledger CSV")))
                .clicked();
            if w.ledger.is_some() && ui.button(tr("Disconnect")).clicked() {
                self.agent.invalidate();
                w.ledger = None;
                w.invalidate();
                w.draft = None;
            }
        });
        if pick {
            self.send(Job::Ledger(self.profile.clone(), None));
            return;
        }
        if let Some((name, l)) = &w.ledger {
            ui.collapsing(
                format!("{}  ·  {}  ·  {}", name, l.rows.len(), tr("Column mapping")),
                |ui| {
                    for col in &l.columns {
                        ui.label(col);
                    }
                },
            );
        } else {
            ui.weak(tr(
                "Local records only. Drop a UTF-8 ledger CSV to compare.",
            ));
        }
        ui.weak(tr("Saved records only. Check undated documents separately. Z gaps are estimates between readings on the same device."));
        let docs = &self.snapshot.documents;
        if w.rows.is_none()
            && let Err(e) = w.refresh(p, docs)
        {
            ui.colored_label(ui.visuals().warn_fg_color, tr(&e.to_string()));
            return;
        }
        let rows = w.rows.as_ref().unwrap();
        let matches = rows.iter().filter(|r| r.matched).count();
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{}  ·  {}", tr("Findings"), rows.len() - matches));
            if matches > 0 {
                ui.checkbox(
                    &mut w.show_matched,
                    format!("{} ({})", tr("Matched"), matches),
                );
            }
            if w.draft.is_none()
                && ui
                    .add_enabled(w.can_draft, egui::Button::new(tr("Draft message")))
                    .clicked()
                && let Ok(groups) = compare(
                    p,
                    &w.month,
                    docs,
                    w.ledger.as_ref().map(|(_, l)| l.as_ref()),
                )
            {
                w.stale = false;
                w.draft = draft_message(p, &w.month, &groups, language::turkish());
            }
        });
        if let Some(text) = &mut w.draft {
            if w.stale {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    tr("Records changed. Recheck this draft."),
                );
            }
            ui.label(tr("Editable draft only. Verify before sharing."));
            ui.add(
                egui::TextEdit::multiline(text)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY),
            );
            if ui.button(tr("Copy draft")).clicked() {
                ui.ctx().copy_text(text.clone());
            }
            if ui.button(tr("Discard draft")).clicked() {
                w.draft = None;
            }
        }
        let mut open = None;
        let mut visible = rows.iter().filter(|r| !r.matched || w.show_matched);
        for r in visible.by_ref().take(w.limit) {
            design::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.colored_label(
                    if r.matched {
                        egui::Color32::LIGHT_GREEN
                    } else {
                        ui.visuals().warn_fg_color
                    },
                    format!("{}   {}", tr(r.title), r.detail),
                );
                for rec in &r.records {
                    ui.label(rec);
                }
                for id in &r.ids {
                    if let Some(d) = docs.iter().find(|d| d.id == *id && d.profile_id == p.id) {
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(!self.busy, egui::Button::new(tr("View")))
                                .clicked()
                            {
                                open = Some(d.clone());
                            }
                            ui.strong(&d.file_name);
                            ui.label(format!(
                                "{}   {}   #{}   {} {}   {}",
                                d.value("date"),
                                d.value("seller_tax_id"),
                                d.value("document_number"),
                                d.value("gross_total"),
                                d.value("currency"),
                                d.device_serial
                            ));
                            ui.weak(if d.status == ReviewStatus::Approved {
                                tr("Approved record")
                            } else {
                                tr("Draft")
                            });
                        });
                    }
                }
            });
        }
        if visible.next().is_some() && ui.button(tr("Show more")).clicked() {
            w.limit += 30;
        }
        if let Some(doc) = open {
            self.open_review(doc);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ledger_and_message_stay_with_their_owner() {
        let profile = Profile::new("Demo".into(), "1234567890".into()).unwrap();
        let ledger=Ledger::parse(b"taxpayer_id,date,document_type,seller_tax_id,document_number,gross_total,currency\n1234567890,2026-12-02,receipt,2222222222,0005,900,TRY",&profile).unwrap();
        let mut w = Workspace::default();
        w.set_ledger(profile.id.clone(), "sample.csv".into(), ledger);
        w.month = "2026-12".into();
        w.refresh(&profile, &[]).unwrap();
        assert!(w.can_draft);
        w.draft = Some("edited".into());
        w.invalidate();
        assert!(w.stale);
        assert!(
            w.refresh(&Profile::new("B".into(), "1234567890".into()).unwrap(), &[])
                .is_err()
        );
        assert!(w.rows.is_none());
    }
}
