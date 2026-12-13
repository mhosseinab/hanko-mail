//! Pages of a PDF drawn as pictures, in the same kind of process that reads its text.

use super::child::{bad_child, form_fan, packed_spaces, CHILD};
use super::common::*;
use hankomail_lib::extract::child::{draw_in_child, Drawn, ARGUMENT};
use hankomail_lib::extract::{reader::Reader, Limits, Status};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn draw(bytes: &[u8], page: u32, width: u32) -> Result<Drawn, Status> {
    draw_in_child(Path::new(CHILD), &[ARGUMENT], bytes, page, width, &Limits::default()).unwrap()
}

/// The width and height that a PNG says it has.
fn size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let number = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (number(16), number(20))
}

fn page_of(media_box: &str) -> Vec<u8> {
    pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [{media_box}] >>").into_bytes(),
    ])
}

#[test]
fn a_page_is_drawn_in_the_width_that_is_asked_for() {
    let (first, last) = (draw(&fixture("chromium.pdf"), 1, 600).unwrap(), draw(&fixture("chromium.pdf"), 5, 900).unwrap());
    assert_eq!((first.pages, last.pages), (5, 5));
    assert!((599..=600).contains(&size(&first.png).0), "{:?}", size(&first.png));
    assert!((899..=900).contains(&size(&last.png).0), "{:?}", size(&last.png));
    assert!(size(&first.png).1 > 600);
}

/// Helvetica is named in the file and not in it, as in many: its letters come with the app.
#[test]
fn letters_of_a_font_that_is_not_in_the_file_are_drawn() {
    let text = draw(&one_page("", b"BT /F1 40 Tf 50 700 Td (Hello) Tj ET", &[]), 1, 600).unwrap();
    let blank = draw(&one_page("", b"", &[]), 1, 600).unwrap();
    assert_eq!(size(&text.png), size(&blank.png));
    assert!(text.png.len() > blank.png.len() + 200, "{} and {}", text.png.len(), blank.png.len());
}

#[test]
fn a_page_of_any_size_gives_a_picture_that_fits_in_memory() {
    for (media_box, width) in [("0 0 600 800", 1_000_000), ("0 0 1000000 1000000", 2000), ("0 0 1 14000", 2000), ("0 0 14000 14000", 0)] {
        let png = draw(&page_of(media_box), 1, width).unwrap().png;
        let (w, h) = if png.is_empty() { (1, 1) } else { size(&png) };
        assert!(w >= 1 && h >= 1 && w as u64 * h as u64 <= 12_000_000, "{media_box}: {w} × {h}");
    }
}

#[test]
fn a_page_that_is_not_there_has_no_picture() {
    for page in [0, 2, u32::MAX] {
        assert_eq!(draw(&page_of("0 0 600 800"), page, 600).unwrap(), Drawn { pages: 1, png: vec![] });
    }
}

#[test]
fn a_file_that_cannot_be_drawn_says_why() {
    assert_eq!(draw(&fixture("locked.pdf"), 1, 600), Err(Status::Locked));
    assert_eq!(draw(b"not a PDF", 1, 600), Err(Status::Broken));
    let large = vec![0; 25 * 1024 * 1024 + 1];
    let file = draw_in_child(Path::new("/no/such/program"), &[], &large, 1, 600, &Limits::default());
    assert_eq!(file.unwrap(), Err(Status::TooLarge));
    assert!(draw_in_child(Path::new("/no/such/program"), &[], b"x", 1, 600, &Limits::default()).is_err());
}

#[test]
fn a_hostile_page_ends_in_time_and_the_next_file_is_drawn() {
    for file in [form_fan(), packed_spaces()] {
        let start = Instant::now();
        assert!(draw(&file, 1, 600).map_or(true, |drawn| drawn.png.is_empty()));
        assert!(start.elapsed() < Duration::from_secs(21), "{:?}", start.elapsed());
    }
    assert!(!draw(&fixture("cairo.pdf"), 1, 600).unwrap().png.is_empty());
}

#[test]
fn an_answer_that_is_not_a_picture_is_not_passed_on() {
    let limits = Limits { time: Duration::from_secs(5), ..Limits::default() };
    for how in ["garbage", "endless", "abort", "exit", "too-much-text", "huge-picture"] {
        let drawn = draw_in_child(&bad_child(), &[how], b"x", 1, 600, &limits).unwrap();
        assert_eq!(drawn, Err(Status::Broken), "{how}");
    }
}

#[tokio::test]
async fn the_reader_draws_pages_without_its_queue() {
    let file = Arc::new(fixture("cairo.pdf"));
    let drawn = Reader::new(CHILD.into(), &[ARGUMENT]).draw(file.clone(), 1, 600).await.unwrap().unwrap();
    assert!(drawn.pages >= 1 && !drawn.png.is_empty());
    assert!(Reader::new("/no/such/program".into(), &[]).draw(file, 1, 600).await.is_err());
}
