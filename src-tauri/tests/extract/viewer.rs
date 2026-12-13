//! What the viewer shows of a web page, a Word file and a sheet: all of it read in the same kind of
//! process as the text for search.

use super::child::{bad_child, CHILD};
use super::common::*;
use hankomail_lib::extract::child::{clean_in_child, ARGUMENT};
use hankomail_lib::extract::{reader::Reader, FileText, Limits, Status};
use std::path::Path;
use std::time::Duration;

fn clean(bytes: &[u8]) -> FileText {
    clean_in_child(Path::new(CHILD), &[ARGUMENT], bytes, &Limits::default()).unwrap()
}

fn cleaned(bytes: &[u8]) -> String {
    let file = clean(bytes);
    assert_eq!((file.status, file.parts.len()), (Status::Read, 1));
    file.parts[0].text.clone()
}

#[test]
fn a_web_page_keeps_its_look_and_loses_all_that_acts() {
    let html = cleaned(
        b"<!doctype html><title>Offer</title><style>p{position:fixed}</style><script>steal()</script>
          <h1 onclick=\"steal()\">Offer</h1><table><tr><td style=\"color:red;position:absolute\">12</td></tr></table>
          <form action=\"https://example.com\"><input name=\"password\"></form><iframe src=\"https://example.com\"></iframe>
          <a href=\"javascript:steal()\">bad</a><a href=\"https://example.com/a\">good</a>",
    );
    for kept in ["<h1>Offer</h1>", "<table>", "color:red", "https://example.com/a"] {
        assert!(html.contains(kept), "{kept} is not in {html}");
    }
    for gone in ["script", "steal", "onclick", "position", "<form", "<input", "<iframe", "<style", "<title"] {
        assert!(!html.contains(gone), "{gone} is in {html}");
    }
}

#[test]
fn a_web_page_is_read_in_the_encoding_it_names() {
    assert!(cleaned(b"<meta charset=\"windows-1252\"><p>Gr\xFC\xDFe</p>").contains("Gr\u{fc}\u{df}e"));
}

#[test]
fn a_web_page_that_is_none_or_too_large_says_so() {
    assert_eq!(clean(b"\x00\x01\x02\x03").status, Status::Broken);
    let long = clean("<p>word</p>".repeat(300_000).as_bytes());
    assert_eq!(long.status, Status::Partial);
    assert!(long.parts[0].text.starts_with("<p>word</p>"));
    let large = vec![b'a'; 25 * 1024 * 1024 + 1];
    let file = clean_in_child(Path::new("/no/such/program"), &[], &large, &Limits::default());
    assert_eq!(file.unwrap().status, Status::TooLarge);
    assert!(clean_in_child(Path::new("/no/such/program"), &[], b"x", &Limits::default()).is_err());
}

#[test]
fn a_child_that_fails_gives_no_page() {
    let limits = Limits { time: Duration::from_secs(5), ..Limits::default() };
    for how in ["garbage", "endless", "abort", "exit", "too-much-text", "answer-then-abort"] {
        let file = clean_in_child(&bad_child(), &[how], b"x", &limits).unwrap();
        assert_eq!((file.status, file.parts.len()), (Status::Broken, 0), "{how}");
    }
}

#[tokio::test]
async fn the_reader_shows_a_file_by_its_kind_without_its_queue() {
    let reader = Reader::new(CHILD.into(), &[ARGUMENT]);
    let page = reader.show("a.HTML".into(), String::new(), b"<p>Hi <b>you</b></p>".to_vec()).await.unwrap();
    assert!(page.parts[0].text.contains("<b>you</b>"));
    let word = reader.show("a.docx".into(), String::new(), docx(&paragraph("Hello"), &[])).await.unwrap();
    assert_eq!(word.parts[0].text, "Hello");
    let none = Reader::new("/no/such/program".into(), &[]);
    assert!(none.show("a.html".into(), String::new(), b"x".to_vec()).await.is_err());
}
