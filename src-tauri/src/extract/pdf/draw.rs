//! A page of a PDF as a picture. The same holds as for its text: only in the child process.

use super::{open, too_large};
use crate::extract::child::Drawn;
use crate::extract::Status;
use hayro::hayro_interpret::InterpreterSettings;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
use std::panic::{catch_unwind, AssertUnwindSafe};

/// The most pixels of a picture: a page of A4 in 2,900 by 4,100. A page may say that it has any size.
const PIXELS: f32 = 12_000_000.0;
/// The longest side of a picture.
const SIDE: f32 = 16_000.0;
/// The most that the child may answer with: four bytes for a pixel, when nothing can be packed.
pub const MOST_BYTES: usize = PIXELS as usize * 4 + 1024 * 1024;

pub fn page(bytes: Vec<u8>, page: u32, width: u32) -> Result<Drawn, Status> {
    let pdf = open(bytes)?;
    let pages = pdf.pages().len() as u32;
    if pages == 0 {
        return Err(Status::Broken);
    }
    let Some(page) = (page as usize).checked_sub(1).and_then(|at| pdf.pages().get(at)) else {
        return Ok(Drawn { pages, png: Vec::new() });
    };
    // A fault in hayro leaves the other pages of the file to look at.
    let png = catch_unwind(AssertUnwindSafe(|| {
        let (w, h) = page.render_dimensions();
        let scale = (width.max(1) as f32 / w).min((PIXELS / w / h).sqrt()).min(SIDE / w.max(h));
        if too_large(page) || !scale.is_finite() || w * scale < 1.0 || h * scale < 1.0 {
            return None;
        }
        let size = PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE };
        render(page, &RenderCache::new(), &InterpreterSettings::default(), &RenderSettings::default(), &size).into_png().ok()
    }));
    Ok(Drawn { pages, png: png.ok().flatten().unwrap_or_default() })
}

/// Whether an answer of the child is a PNG of a size that `page` makes.
pub fn is_picture(png: &[u8]) -> bool {
    let side = |at: usize| png.get(at..at + 4).map_or(f32::MAX, |side| u32::from_be_bytes(side.try_into().unwrap()) as f32);
    png.starts_with(b"\x89PNG\r\n\x1a\n") && side(16) * side(20) <= PIXELS
}
