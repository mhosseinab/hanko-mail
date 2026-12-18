//! Turns an attached file into text. Files come from strangers, so the app never calls `read`
//! itself: it starts a child process with `child::read_in_child`, and the child calls `read`.

mod archive;
pub mod backfill;
pub mod child;
#[cfg(windows)]
mod container;
mod docx;
mod html;
mod kind;
pub mod limit;
mod markdown;
mod out;
mod pdf;
#[cfg(test)]
pub(crate) use pdf::draw::page as draw_test_page;
pub mod reader;
mod sheet;
mod text;

pub use kind::{first_status, is_web_page};
pub(crate) use markdown::to_html;
use kind::Kind;
use out::Out;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// What became of a file. The names are the ones the app stores and shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Read,
    /// A limit was reached: the parts hold what came before it.
    Partial,
    /// A PDF without any text in it.
    Scan,
    /// It needs a password.
    Locked,
    TooLarge,
    Unsupported,
    Broken,
}

impl Status {
    /// The name it is stored under.
    pub fn name(self) -> &'static str {
        match self {
            Status::Read => "read",
            Status::Partial => "partial",
            Status::Scan => "scan",
            Status::Locked => "locked",
            Status::TooLarge => "too-large",
            Status::Unsupported => "unsupported",
            Status::Broken => "broken",
        }
    }
}

/// The text of one page of a PDF, of one sheet, or of a whole file of another kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub page: Option<u32>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileText {
    pub status: Status,
    pub parts: Vec<Part>,
}

impl FileText {
    pub(crate) fn empty(status: Status) -> Self {
        FileText { status, parts: Vec::new() }
    }
}

#[derive(Clone, Debug)]
pub struct Limits {
    pub file_bytes: usize,
    pub pages: usize,
    pub text_bytes: usize,
    /// What a ZIP file may grow to. A PDF is held back by the limits of its process instead.
    pub unpacked_bytes: u64,
    /// How many times its own size a ZIP file may grow to, once it is past 10 MB.
    pub unpacked_ratio: u64,
    /// When the parent kills the child. The child itself stops reading a little before.
    pub time: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            file_bytes: 25 * 1024 * 1024,
            pages: 300,
            text_bytes: 2 * 1024 * 1024,
            unpacked_bytes: 200 * 1024 * 1024,
            unpacked_ratio: 200,
            time: Duration::from_secs(20),
        }
    }
}

/// Reads a file in this process. A parser may crash or hang on a hostile file: see `child`.
pub fn read(name: &str, mime: &str, bytes: &[u8]) -> FileText {
    read_within(name, mime, bytes, &Limits::default())
}

/// The HTML of a web page, cleaned as that of a mail. In this process, as `read`.
pub fn clean(bytes: &[u8]) -> FileText {
    let mut out = Out::new(&Limits::default());
    let cleaned = html::clean(bytes, &mut out);
    out.finish(cleaned)
}

pub fn read_within(name: &str, mime: &str, bytes: &[u8], limits: &Limits) -> FileText {
    if bytes.len() > limits.file_bytes {
        return FileText::empty(Status::TooLarge);
    }
    let mut out = Out::new(limits);
    let read = match kind::of(name, mime, bytes, limits) {
        Ok(Kind::Pdf) => pdf::read(bytes, limits, &mut out),
        Ok(Kind::Docx) => docx::read(bytes, limits, &mut out),
        Ok(Kind::Sheet(format)) => sheet::read(bytes, format, &mut out),
        Ok(Kind::Html) => html::read(bytes, &mut out),
        Ok(Kind::Csv) => text::read_csv(bytes, &mut out),
        Ok(Kind::Text) => text::read_plain(bytes, &mut out),
        Err(status) => Err(status),
    };
    out.finish(read)
}
