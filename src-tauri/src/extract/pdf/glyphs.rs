//! Notes the text and the place of every glyph that a page draws.

use hayro_cmap::{BfString, WritingMode};
use hayro_interpret::font::{Glyph, GlyphRun};
use hayro_interpret::{BlendMode, ClipPath, Device, DrawMode, DrawProps, Image, ImageDrawProps, SoftMask};
use hayro_syntax::object::{Dict, String as PdfString};
use kurbo::{BezPath, Point, Vec2};
use std::panic::resume_unwind;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;

/// A full page of small print has ten thousand. The rest of a page with more is left out.
const MOST_UNITS: usize = 200_000;
/// Forms that a page draws, and areas it draws in. Forms can call each other without end.
const MOST_AREAS: usize = 50_000;

/// A glyph, or several that the file says stand for one text.
#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    pub text: String,
    /// The direction of writing, as a vector of length 1.
    pub direction: (f32, f32),
    /// The place along that direction, and across it, where up is more.
    pub along: f32,
    pub across: f32,
    pub width: f32,
    pub size: f32,
    /// The text was given by the file in reading order, not read from its glyphs.
    pub given: bool,
    /// It is in the file but not to be seen.
    hidden: bool,
}

impl Unit {
    pub fn same_direction(&self, other: &Unit) -> bool {
        self.direction.0 * other.direction.0 + self.direction.1 * other.direction.1 > 0.99
    }

    pub fn same_line(&self, other: &Unit) -> bool {
        self.same_direction(other) && (self.across - other.across).abs() < 0.4 * self.size.max(other.size)
    }
}

pub struct Glyphs<'f> {
    units: Vec<Unit>,
    /// For each open mark, the text that the file gives for it and the first unit it covers.
    marks: Vec<Option<(String, usize)>>,
    areas: usize,
    picture: bool,
    deadline: Instant,
    /// True while a font of the page is gone.
    no_font: &'f AtomicBool,
}

impl<'f> Glyphs<'f> {
    pub fn new(deadline: Instant, no_font: &'f AtomicBool) -> Self {
        Glyphs { units: Vec::new(), marks: Vec::new(), areas: 0, picture: false, deadline, no_font }
    }

    /// What the page shows. Hidden text counts only on a page with a picture: there it is what a
    /// scanner recognised.
    pub fn units(self) -> Vec<Unit> {
        let picture = self.picture;
        self.units.into_iter().filter(|unit| picture || !unit.hidden).collect()
    }

    /// Leaves the page by unwinding once it is too much; `units` in mod.rs waits for it.
    fn check(&self) {
        if self.units.len() >= MOST_UNITS || self.areas >= MOST_AREAS || Instant::now() >= self.deadline {
            resume_unwind(Box::new(()));
        }
    }
}

impl Device<'_> for Glyphs<'_> {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, '_>, props: DrawProps<'_>, mode: &DrawMode) {
        let hidden = matches!(mode, DrawMode::Invisible);
        // Letters with an outline in another colour are drawn twice; the line drops the second.
        for glyph in run.glyphs() {
            self.check();
            if self.no_font.load(Relaxed) && has_no_shape(glyph) {
                continue;
            }
            let text = match glyph.as_unicode() {
                Some(BfString::Char(c)) => c.to_string(),
                Some(BfString::String(text)) => text,
                // Fonts that programs draw themselves mostly keep the codes of the letters.
                None => match (&**glyph, char::from_u32(glyph.char_code())) {
                    (Glyph::Type3(_), Some(c @ ' '..='~')) => c.to_string(),
                    _ => continue,
                },
            };
            let place = props.transform * glyph.transform();
            let start = place * Point::ZERO;
            let vector = |x, y| place * Point::new(x, y) - start;
            // The places of a font are in thousandths of its size.
            let size = vector(0.0, 1000.0).hypot();
            let advance = match &**glyph {
                Glyph::Outline(glyph) => glyph.advance_width(),
                Glyph::Type3(glyph) => glyph.advance_width(),
            };
            let (way, width) = match run.writing_mode() {
                WritingMode::Horizontal => {
                    (vector(1000.0, 0.0), vector(f64::from(advance.unwrap_or(0.0)), 0.0).hypot())
                }
                WritingMode::Vertical => (vector(0.0, -1000.0), size),
            };
            self.units.push(Unit { hidden, ..unit(text, start, way, width, size) });
        }
    }

    fn begin_marked_content(&mut self, _: &[u8], properties: Option<&Dict<'_>>) {
        let given = properties.and_then(|properties| properties.get::<PdfString<'_>>(b"ActualText"));
        self.marks.push(given.map(|text| (text_string(text.as_bytes()), self.units.len())));
    }

    /// Puts the text that the file gives in the place of the glyphs drawn for it.
    fn end_marked_content(&mut self) {
        let Some(Some((text, start))) = self.marks.pop() else { return };
        let covered = self.units.get(start..).unwrap_or_default();
        let Some(first) = covered.first() else {
            // Nothing was drawn, as for a letter that only joins or parts two others.
            if let Some(last) = self.units.last_mut().filter(|_| !text.contains(char::is_alphanumeric)) {
                last.text += &text;
            }
            return;
        };
        let mut whole = Unit { text, given: true, ..first.clone() };
        for unit in covered.iter().filter(|unit| unit.same_line(first)) {
            let end = (whole.along + whole.width).max(unit.along + unit.width);
            whole.along = whole.along.min(unit.along);
            whole.width = end - whole.along;
        }
        self.units.truncate(start);
        self.units.push(whole);
    }

    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'_>, _: &DrawMode) {}
    /// Comes before every form, so this is where forms without end are stopped.
    fn push_clip_path(&mut self, _: &ClipPath) {
        self.areas += 1;
        self.check();
    }
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'_>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_image(&mut self, _: Image<'_, '_>, _: ImageDrawProps<'_>) {
        self.picture = true;
    }
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

/// True in the font that stands in for those which are not in the file.
fn has_no_shape(glyph: &Glyph<'_>) -> bool {
    matches!(glyph, Glyph::Outline(glyph) if glyph.outline().is_empty())
}

fn unit(text: String, start: Point, way: Vec2, width: f64, size: f64) -> Unit {
    let direction = if way.hypot() > 0.0 { way / way.hypot() } else { Vec2::new(1.0, 0.0) };
    Unit {
        text,
        direction: (direction.x as f32, direction.y as f32),
        along: (start.x * direction.x + start.y * direction.y) as f32,
        across: (start.y * direction.x - start.x * direction.y) as f32,
        width: width as f32,
        size: size as f32,
        given: false,
        hidden: false,
    }
}

/// Text outside of a page's drawing: UTF-16 or UTF-8 with a mark in front, otherwise nearly Latin-1.
fn text_string(bytes: &[u8]) -> String {
    match bytes {
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => bytes.iter().copied().map(char::from).collect(),
    }
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().copied().map(unit).collect();
    String::from_utf16_lossy(&units)
}
