//! Files made to hurt: each must come back quickly, with little memory and the right status.

use super::common::*;
use hankomail_lib::extract::{read, read_within, Limits, Status};
use std::io::Write;
use std::time::{Duration, Instant};

/// Reads within a few seconds, whatever the file.
fn status(name: &str, bytes: &[u8]) -> Status {
    let start = Instant::now();
    let file = read(name, "", bytes);
    assert!(start.elapsed() < Duration::from_secs(10), "took {:?}", start.elapsed());
    file.status
}

/// Packs as PDF files want it: with two bytes before. The sum at the end is missing, which readers bear.
fn deflate(bytes: &[u8]) -> Vec<u8> {
    let mut file = zip(&[("a", bytes)]);
    // The packed bytes follow the local header: 30 bytes and the name.
    let size = u32::from_le_bytes(file[18..22].try_into().unwrap()) as usize;
    file.drain(..31);
    file.truncate(size);
    [vec![0x78, 0x9C], file].concat()
}

#[test]
fn a_zip_bomb_is_too_large_by_ratio_and_by_size() {
    let spaces = vec![b' '; 60_000_000];
    let bomb = docx_with("<w:document/>", &[("word/media/a", std::str::from_utf8(&spaces).unwrap())]);
    assert!(bomb.len() < 100_000);
    assert_eq!(status("a.docx", &bomb), Status::TooLarge);

    let limits = Limits { unpacked_bytes: 5_000, unpacked_ratio: 1_000_000, ..Limits::default() };
    let file = docx(&paragraph(&"word ".repeat(2_000)), &[]);
    assert_eq!(read_within("a.docx", "", &file, &limits).status, Status::TooLarge);
}

#[test]
fn a_zip_bomb_with_a_lying_size_is_still_caught() {
    let spaces = " ".repeat(60_000_000);
    let mut bomb = xlsx(&[("a", &spaces)]);
    // Claim 100 bytes in both headers wherever the true size stands.
    let packed = u32::try_from(spaces.len()).unwrap();
    let mut lies = 0;
    for at in 0..bomb.len() - 4 {
        let size = u32::from_le_bytes(bomb[at..at + 4].try_into().unwrap());
        if (packed..packed + 1_000).contains(&size) {
            bomb[at..at + 4].copy_from_slice(&100u32.to_le_bytes());
            lies += 1;
        }
    }
    assert_eq!(lies, 2);
    assert!(matches!(status("a.xlsx", &bomb), Status::TooLarge | Status::Broken));
}

#[test]
fn deeply_nested_xml_does_not_overflow_the_stack() {
    let deep = "<w:tbl><w:tr><w:tc>".repeat(200_000);
    let file = docx_with(&format!("<w:document>{deep}"), &[]);
    assert_eq!(status("a.docx", &file), Status::Broken);
    // Rows inside rows hold no cells. What counts is that this comes back.
    status("a.xlsx", &xlsx(&[("a", &"<row>".repeat(300_000))]));
    let html = "<div><table><tr><td>".repeat(200_000) + "end";
    assert_eq!(status("a.html", html.as_bytes()), Status::Read);
}

#[test]
fn external_entities_are_refused_and_never_opened() {
    let secret = std::env::temp_dir().join(format!("hankomail-extract-{}", std::process::id()));
    std::fs::write(&secret, "leaked").unwrap();
    let doctype = format!(r#"<!DOCTYPE d [<!ENTITY x SYSTEM "file://{}">]>"#, secret.display());
    let word = docx_with(&format!("{doctype}<w:document><w:p><w:t>&x;</w:t></w:p></w:document>"), &[]);
    let sheet = zip(&[
        ("xl/workbook.xml", format!("{doctype}<workbook><sheets/></workbook>").as_bytes()),
        ("xl/_rels/workbook.xml.rels", b"<Relationships/>"),
    ]);
    let page = format!("{doctype}<html><p>&x;</p></html>");
    let results = [read("a.docx", "", &word), read("a.xlsx", "", &sheet), read("a.html", "", page.as_bytes())];
    std::fs::remove_file(&secret).unwrap();
    assert_eq!(results[0].status, Status::Broken);
    assert_eq!(results[1].status, Status::Broken);
    assert!(results.iter().flat_map(|file| &file.parts).all(|part| !part.text.contains("leaked")));
}

#[test]
fn entities_that_multiply_are_refused() {
    let bomb = r#"<!DOCTYPE d [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;">]><w:document><w:p><w:t>&b;</w:t></w:p></w:document>"#;
    assert_eq!(status("a.docx", &docx_with(bomb, &[])), Status::Broken);
}

#[test]
fn broken_and_truncated_pdfs_are_broken_or_give_what_they_have() {
    let whole = fixture("chromium.pdf");
    assert_eq!(status("a.pdf", b"%PDF-1.7\nnothing here"), Status::Broken);
    let start = read("a.pdf", "", &whole[..whole.len() / 3]);
    assert_eq!(start.status, Status::Partial);
    assert!(start.parts[0].text.starts_with("Rechnung Nr. 2041\n"), "{:?}", start.parts[0]);
    let mut noise = whole.clone();
    for (i, byte) in noise.iter_mut().enumerate().skip(1_000) {
        if i % 97 == 0 {
            *byte = byte.wrapping_add(i as u8);
        }
    }
    status("a.pdf", &noise);
}

#[test]
fn a_page_tree_without_end_stops() {
    let loops = pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [2 0 R 3 0 R 2 0 R] /Count 999999999 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Contents 5 0 R /Resources << /Font << /F1 4 0 R >> >> >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream("", b"BT /F1 10 Tf (Once) Tj ET"),
    ]);
    let file = read("a.pdf", "", &loops);
    assert!(file.parts.len() <= 1, "the page is listed {} times", file.parts.len());
}

#[test]
fn pages_past_the_limit_are_left_out() {
    let kids: String = (0..350).map(|i| format!("{} 0 R ", i + 5)).collect();
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{kids}] /Count 350 >>").into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream("", b"BT /F1 10 Tf (Page) Tj ET"),
    ];
    objects.extend((0..350).map(|_| b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Contents 4 0 R /Resources << /Font << /F1 3 0 R >> >> >>".to_vec()));
    let file = read("a.pdf", "", &pdf(&objects));
    assert_eq!((file.status, file.parts.len()), (Status::Partial, 300));
}

#[test]
fn a_huge_pdf_stream_stops_at_the_limit() {
    let mut content = b"BT /F1 10 Tf (Start) Tj ET ".to_vec();
    content.resize(150_000_000, b' ');
    let packed = deflate(&content);
    drop(content);
    let file = pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Contents 5 0 R /Resources << /Font << /F1 4 0 R >> >> >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream("/Filter /FlateDecode", &packed),
    ]);
    assert!(file.len() < 400_000);
    assert_eq!(status("a.pdf", &file), Status::Partial);
}

#[test]
fn forms_that_call_themselves_or_each_other_stop() {
    let dict = "/Type /XObject /Subtype /Form /BBox [0 0 9 9] /Resources << /Font << /F1 4 0 R >> /XObject << /X1 6 0 R /X2 7 0 R >> >>";
    let twice = |_| stream(dict, b"BT /F1 10 Tf (x) Tj ET /X1 Do /X2 Do /X1 Do /X2 Do");
    let file = one_page("/XObject << /X1 6 0 R >>", b"/X1 Do", &[twice(1), twice(2)]);
    assert_eq!(status("a.pdf", &file), Status::Partial);
}

#[test]
fn text_stops_at_its_limit_on_a_whole_character() {
    let file = read("a.txt", "", "ü".repeat(2_000_000).as_bytes());
    assert_eq!(file.status, Status::Partial);
    assert!(file.parts[0].text.len() <= 2 * 1024 * 1024);
    assert!(file.parts[0].text.chars().all(|c| c == 'ü'));

    let rows: String = (1..=60_000).map(|i| format!("<row r=\"{i}\">{}</row>", cell(&format!("A{i}"), &"w".repeat(50)))).collect();
    let file = read("a.xlsx", "", &xlsx(&[("a", &rows), ("b", &rows)]));
    assert_eq!((file.status, file.parts.len()), (Status::Partial, 1));
}

#[test]
fn a_file_past_the_size_limit_is_not_read() {
    assert_eq!(status("a.txt", &vec![b'a'; 25 * 1024 * 1024 + 1]), Status::TooLarge);
}

#[test]
fn cells_at_the_far_corners_of_a_sheet_stay_cheap() {
    let rows = format!("<row r=\"1\">{}</row><row r=\"1048576\">{}</row>", cell("A1", "first"), cell("XFD1048576", "last"));
    let file = read("a.xlsx", "", &xlsx(&[("a", &rows)]));
    assert_eq!(file.status, Status::Read);
    assert!(file.parts[0].text.len() < 200, "{}", file.parts[0].text.len());
    // Excel 97 sheets are laid out in full, so this one is refused.
    let mut far = std::io::Cursor::new(Vec::new());
    far.write_all(&xls("a", &[(0, 0, "first"), (65_535, 16_383, "last")], &[])).unwrap();
    assert_eq!(status("a.xls", far.get_ref()), Status::TooLarge);
}

#[test]
fn reading_stops_when_the_time_is_up() {
    let rows: String = (1..=20_000).map(|i| format!("<row r=\"{i}\">{}</row>", cell(&format!("A{i}"), "w"))).collect();
    let limits = Limits { time: Duration::ZERO, ..Limits::default() };
    for (name, file) in [("a.xlsx", xlsx(&[("a", &rows)])), ("a.pdf", fixture("chromium.pdf"))] {
        assert_eq!(read_within(name, "", &file, &limits).status, Status::Partial);
    }
}

#[test]
fn the_end_that_a_pdf_has_lost_leaves_no_made_up_words() {
    let whole = fixture("chromium.pdf");
    let all: String = read("a.pdf", "", &whole).parts.into_iter().map(|part| part.text + "\n").collect();
    // One word gets a mark without width between its letters; why is not known. It shows no wrong letter.
    let all = all.replace('\u{200c}', "");
    let known: Vec<&str> = all.split_whitespace().collect();
    let mut found = 0;
    for tenth in 1..10 {
        for part in read("a.pdf", "", &whole[..whole.len() * tenth / 10]).parts {
            for word in part.text.replace('\u{200c}', "").split_whitespace() {
                found += 1;
                assert!(known.contains(&word), "{word:?} on page {:?} with {tenth} tenths of the file", part.page);
            }
        }
    }
    assert!(found > 0);
}
