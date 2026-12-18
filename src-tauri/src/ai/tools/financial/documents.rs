//! A file is a document in its own right. Never check a value against another
//! file, or against the covering message. Only read through the masked window.
use std::collections::{BTreeMap, BTreeSet};

use super::{collect, evidence, find, json, types, Basis, Mask, Period, Result, Value, Window};
use crate::ai::amount::amounts_with_currency;
use super::super::{hide, text, MOST};

pub(super) type Issues = BTreeMap<String, BTreeSet<i64>>;

const UNREADABLE: &str = "Incomplete or unreadable attachments";
const WAITING: &str = "Waiting for download or indexing";

pub(super) struct Documents {
    pub batches: Vec<collect::Batch>,
    pub opened: Vec<(i64, i64)>,
    pub issues: Issues,
    pub done: usize,
}

impl Documents {
    pub fn waiting(&self) -> impl Iterator<Item = i64> + '_ {
        self.issues.get(WAITING).into_iter().flatten().copied()
    }

    fn pdf_status(&mut self, id: i64, statuses: &str) -> usize {
        let mut read = 0;
        for status in statuses.split(',').filter(|s| !s.is_empty()) {
            let issue = match status {
                "read" => { read += 1; continue }
                "scan" => super::scans::PENDING,
                "locked" => "Password-protected PDFs need manual review",
                "waiting" | "pending" => WAITING,
                "too-large" => "PDFs over the file size limit",
                _ => UNREADABLE,
            };
            self.issues.entry(issue.into()).or_default().insert(id);
        }
        read
    }
}

pub(super) fn read(w: &Window, m: &mut Mask, files: bool, ids: &[i64]) -> Result<Documents> {
    let (body, _, _) = collect::batch(w, m, false, ids)?;
    let done = body.done;
    let mut docs = Documents { batches: vec![body], opened: Vec::new(), issues: Issues::new(), done };
    let list = ids[..done].iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    if !files {
        // Only names already visible in mail may be checked with file access off.
        let sql = format!("SELECT id FROM mail WHERE id IN ({list}) AND attachments LIKE '%.pdf%'");
        for row in find(w, m, &sql, done)?.rows {
            if let types::Value::Integer(id) = row[0] {
                docs.issues.entry("PDFs skipped because AI attachment access is off".into()).or_default().insert(id);
            }
        }
        return Ok(docs);
    }
    let messages = find(w, m, &format!("SELECT id, pdf_status FROM mail WHERE id IN ({list}) AND (attachments IS NOT NULL OR pdf_status IS NOT NULL)"), done)?;
    for row in messages.rows {
        let types::Value::Integer(id) = row[0] else { continue };
        let expected = docs.pdf_status(id, &text(&row[1]));
        let sql = format!("SELECT document, part, name, text, complete, pdf FROM files WHERE message = {id} ORDER BY document, part");
        let parts = find(w, m, &sql, 128)?;
        if parts.total > parts.rows.len() || w.met().held.contains(&id) {
            docs.issues.entry(UNREADABLE.into()).or_default().insert(id);
            continue;
        }
        let mut pdfs = 0;
        for pages in parts.rows.chunk_by(|a, b| a[0] == b[0]) {
            let first = &pages[0];
            let types::Value::Integer(part) = first[1] else { continue };
            let name = text(&first[2]);
            if first[4] != types::Value::Integer(1) {
                if first[5] != types::Value::Integer(1) {
                    docs.issues.entry(UNREADABLE.into()).or_default().insert(id);
                }
                continue;
            }
            pdfs += usize::from(first[5] == types::Value::Integer(1));
            let body = pages.iter().map(|page| text(&page[3])).collect::<Vec<_>>().join("\n");
            let hidden = hide(m, &[name, body]);
            let [name, body] = hidden.as_slice() else { docs.issues.entry(UNREADABLE.into()).or_default().insert(id); continue };
            let line = json!({"message":id,"attachment":name,"text":body}).to_string();
            if line.chars().count() > MOST || body.trim().is_empty() {
                docs.issues.entry(UNREADABLE.into()).or_default().insert(id);
                continue;
            }
            docs.opened.push((id, part));
            docs.batches.push(collect::Batch { partial: Vec::new(), texts: vec![(id,body.clone())], sent: line, done: 1 });
        }
        if pdfs < expected {
            docs.issues.entry(UNREADABLE.into()).or_default().insert(id);
        }
    }
    Ok(docs)
}

/// Other-basis dates near a period boundary can corroborate an entry. They
/// cannot put it into the period. Never substitute the delivery date.
pub(super) fn basis(text: &str, requested: Basis) -> Basis {
    if evidence::dates(text, requested).next().is_some() { return requested }
    match requested {
        Basis::Payment => Basis::Invoice,
        Basis::Invoice => Basis::Payment,
    }
}

pub(super) fn select_dates(batch: &mut collect::Batch, p: Period, issues: &mut Issues, mask: &Mask) {
    let mut sent = String::new();
    let mut lines = batch.sent.lines();
    batch.texts.retain_mut(|(id, text)| {
        let Some(line) = lines.next() else { return false };
        if batch.partial.contains(id) {
            issues.entry("Missing or shortened message text".into()).or_default().insert(*id);
            return false;
        }
        let masked = text.split_whitespace().collect::<Vec<_>>().join(" ");
        *text = evidence::restore_months(&masked, mask);
        let kind = basis(text, p.basis);
        let all: BTreeSet<_> = evidence::dates(text, kind).collect();
        if all.is_empty() {
            // Search also finds unrelated uses of words such as "credit".
            // Keep financial amounts for review even if a sibling was verified.
            if !amounts_with_currency(text).is_empty() {
                issues.entry("Documents with a missing transaction date".into()).or_default().insert(*id);
            }
            return false;
        }
        let margin = if kind == p.basis { 0 } else { 45 };
        let eligible: Vec<_> = all.iter().filter(|d| (**d - p.start).num_days() >= -margin && (**d - p.end).num_days() <= margin)
            .map(ToString::to_string).collect();
        if eligible.is_empty() {
            return false;
        }
        let Ok(Value::Object(mut doc)) = serde_json::from_str(line) else { return false };
        doc.remove("date");
        let dates = if *text == masked { json!(eligible) } else { json!(["local"]) };
        doc.insert("basis".into(), json!(kind.title()));
        doc.insert("eligible_dates".into(), dates);
        doc.insert("labelled_totals".into(), json!(evidence::totals(&masked)));
        sent += &Value::Object(doc).to_string();
        sent.push('\n');
        true
    });
    batch.sent = sent;
}
