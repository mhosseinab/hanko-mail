//! The plan follows actual tool calls. Discovery can reopen after a server
//! download, and a verification pass can identify more messages to read.
use super::{Desk, Tools};
use std::collections::HashMap;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Plan {
    /// Verified table descriptions keyed by the exact source IDs and field definitions.
    pub(super) completed: HashMap<String, String>,
    pub(super) oversized: usize,
}

impl Desk {
    pub(super) fn begin(&mut self, tool: &str) -> String {
        if tool == "remote_search" { self.plan.completed.clear() }
        match tool {
            "open" => "read",
            "sql" if !self.tables.is_empty() => "verify",
            _ => "discover",
        }.into()
    }

    pub(super) fn next(&self) -> String {
        let phase = self.step.phase.as_deref().unwrap_or("discover");
        let remaining = self.step.total.saturating_sub(self.step.read);
        let gaps = self.uncollected.len();
        format!("Stage: {phase}. Read {} of {}. Remaining: {remaining}. Unverified: {gaps}. Check gaps before answering.\n",
            self.step.read, self.step.total)
    }
}

impl Tools<'_> {
    pub(super) fn reading(&self, at: usize, total: usize) {
        self.step(|step, _| {
            step.phase = Some("read".into());
            step.read = at as i64;
            step.total = total as i64;
            step.status = None;
        });
    }

    pub(super) fn checking(&self) {
        self.step(|step, _| {
            step.phase = Some("verify".into());
            step.status = Some("Checking the results against your mail…".into());
        });
    }

    pub(in crate::ai) fn answering(&self) {
        if self.line.persist && self.desk().step.n > 0 {
            self.step(|step, _| {
                step.phase = Some("answer".into());
                step.status = Some("Preparing your answer…".into());
            });
        }
    }

    pub(super) fn fits(&self, instruction: &str, text: &str) -> bool {
        let budget = self.line.input_budget(instruction);
        // Include JSON escaping in the estimate, particularly for quoted text.
        serde_json::to_string(text).is_ok_and(|s| s.len() <= budget)
    }

    pub(super) fn smaller_batch(&self, count: usize) -> usize {
        self.line.status("Using smaller batches to fit your model…");
        (count / 2).max(1)
    }
}
