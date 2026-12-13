//! PDF files: plain text, page by page. hayro draws a page without a picture of it; where the words
//! and lines are is worked out here, from the place of every glyph.
//!
//! hayro unpacks a stream whatever its size, and only the limits of the child process (`limit`) end
//! that. So this must never run in the app's own process.

pub(super) mod draw;
mod glyphs;
mod line;
mod lost;

use crate::extract::out::Out;
use crate::extract::{Limits, Status};
use glyphs::Glyphs;
use hayro_interpret::font::FontData;
use hayro_interpret::{interpret_page, Context, InterpreterCache, InterpreterSettings, InterpreterWarning};
use hayro_syntax::page::Page;
use hayro_syntax::{LoadPdfError, Pdf};
use kurbo::{Affine, Rect};
use lost::Lost;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;

/// The most that the drawing of one page may hold when unpacked. Its text takes a hundredth of it.
const DRAWING: usize = 32 * 1024 * 1024;

fn open(bytes: Vec<u8>) -> Result<Pdf, Status> {
    Pdf::new(bytes).map_err(|error| match error {
        LoadPdfError::Decryption(_) => Status::Locked,
        LoadPdfError::Invalid => Status::Broken,
    })
}

/// Whether the drawing of a page unpacks to more than is looked at.
fn too_large(page: &Page) -> bool {
    page.page_stream().is_some_and(|drawing| drawing.len() > DRAWING)
}

pub fn read(bytes: &[u8], limits: &Limits, out: &mut Out) -> Result<(), Status> {
    let pdf = open(bytes.to_vec())?;
    // Stands in for every font that is not in the file. Only the place and the meaning of a glyph are
    // wanted. Its glyph has no width, as hayro would stretch another one to the width in the file.
    let stand_in: FontData = Arc::new(include_bytes!("empty.ttf"));
    // True once a font of the page cannot be read. hayro then takes the codes for letters.
    let no_font = Arc::new(AtomicBool::new(false));
    let settings = InterpreterSettings {
        font_resolver: Arc::new(move |_| Some((stand_in.clone(), 0))),
        warning_sink: {
            let no_font = no_font.clone();
            Arc::new(move |warning| {
                if matches!(warning, InterpreterWarning::UnsupportedFont) {
                    no_font.store(true, Relaxed);
                }
            })
        },
        ..InterpreterSettings::default()
    };
    let cache = InterpreterCache::new();
    let (mut lost, mut empty, mut unread) = (Lost::default(), true, false);
    for (page, number) in pdf.pages().iter().take(limits.pages).zip(1..) {
        if out.stop(0) {
            break;
        }
        let area = Rect::new(0.0, 0.0, 1.0, 1.0);
        let context = Context::new(Affine::IDENTITY, area, &cache, pdf.xref(), settings.clone());
        let gone = lost.of(page);
        no_font.store(gone.font, Relaxed);
        let text = line::text(units(page, context, &no_font, out));
        if gone.drawing || no_font.load(Relaxed) {
            out.cut();
            unread = true;
        }
        empty &= text.is_empty();
        out.add(Some(number), &text);
    }
    if pdf.pages().is_empty() {
        return Err(Status::Broken);
    }
    if empty && !out.is_cut() {
        return Err(Status::Scan);
    }
    if empty && unread {
        return Err(Status::Broken);
    }
    if pdf.pages().len() > limits.pages {
        out.cut();
    }
    Ok(())
}

/// The glyphs of a page, or those before the point where it became too much.
fn units<'a>(page: &'a Page<'a>, mut context: Context<'a>, no_font: &AtomicBool, out: &mut Out) -> Vec<glyphs::Unit> {
    if too_large(page) {
        out.cut();
        return Vec::new();
    }
    let mut glyphs = Glyphs::new(out.deadline(), no_font);
    // hayro has no way to stop in the middle of a page, so the glyphs leave it by unwinding. A fault
    // in hayro ends the same way: what was read of the page is kept.
    if catch_unwind(AssertUnwindSafe(|| interpret_page(page, &mut context, &mut glyphs))).is_err() {
        out.cut();
    }
    glyphs.units()
}
