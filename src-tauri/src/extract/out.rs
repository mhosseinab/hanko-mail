//! Collects the text of a file and keeps it within the limits.

use super::{FileText, Limits, Part, Status};
use std::time::Instant;

pub struct Out {
    parts: Vec<Part>,
    /// Bytes of text that still fit.
    left: usize,
    deadline: Instant,
    /// Something was left out.
    cut: bool,
    /// No more can be read: the text is full or the time is up.
    full: bool,
}

impl Out {
    pub fn new(limits: &Limits) -> Self {
        Out {
            parts: Vec::new(),
            left: limits.text_bytes,
            // Stop before the parent loses patience, so that it gets the text read so far.
            deadline: Instant::now() + limits.time * 3 / 4,
            cut: false,
            full: false,
        }
    }

    /// Adds a page, also an empty one, or the text of a file without pages.
    pub fn add(&mut self, page: Option<u32>, text: &str) {
        let text = text.replace(|c: char| c.is_control() && c != '\n' && c != '\t', "");
        let mut end = text.len().min(self.left);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        self.full |= end < text.len();
        self.left -= end;
        if end > 0 || page.is_some() {
            self.parts.push(Part { page, text: text[..end].to_string() });
        }
    }

    /// Whether to stop reading: the time is up, or `pending` bytes of text do not fit any more.
    pub fn stop(&mut self, pending: usize) -> bool {
        self.full |= pending > self.left || Instant::now() >= self.deadline;
        self.full
    }

    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    pub fn is_cut(&self) -> bool {
        self.cut || self.full
    }

    /// Notes that something was left out.
    pub fn cut(&mut self) {
        self.cut = true;
    }

    pub fn finish(self, read: Result<(), Status>) -> FileText {
        let status = match read {
            // What was read before the damage is still of use.
            Err(Status::Broken) if !self.parts.is_empty() => Status::Partial,
            Err(status) => return FileText::empty(status),
            Ok(()) if self.is_cut() => Status::Partial,
            Ok(()) => Status::Read,
        };
        FileText { status, parts: self.parts }
    }
}
