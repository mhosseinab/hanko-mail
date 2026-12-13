//! Small builders for the files the tests read. All contents are made up.
#![allow(dead_code)]

use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

pub fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

const RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="TARGET"/></Relationships>"#;

/// A Word file with `body` as the content of its body element, and more entries if needed.
pub fn docx(body: &str, more: &[(&str, &str)]) -> Vec<u8> {
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#
    );
    docx_with(&document, more)
}

pub fn docx_with(document: &str, more: &[(&str, &str)]) -> Vec<u8> {
    let rels = RELS.replace("TARGET", "word/document.xml");
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", b"<Types/>"),
        ("_rels/.rels", rels.as_bytes()),
        ("word/document.xml", document.as_bytes()),
    ];
    entries.extend(more.iter().map(|(name, text)| (*name, text.as_bytes())));
    zip(&entries)
}

pub fn paragraph(text: &str) -> String {
    format!("<w:p><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>")
}

/// An Excel file; each sheet is a name and the XML of its rows.
pub fn xlsx(sheets: &[(&str, &str)]) -> Vec<u8> {
    let rels = RELS.replace("TARGET", "xl/workbook.xml");
    let (mut list, mut links, mut parts) = (String::new(), String::new(), Vec::new());
    for (i, (name, rows)) in sheets.iter().enumerate() {
        let n = i + 1;
        list += &format!(r#"<sheet name="{name}" sheetId="{n}" r:id="rId{n}"/>"#);
        links += &format!(
            r#"<Relationship Id="rId{n}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{n}.xml"/>"#
        );
        parts.push((
            format!("xl/worksheets/sheet{n}.xml"),
            format!(
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{rows}</sheetData></worksheet>"#
            ),
        ));
    }
    let workbook = format!(
        r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>{list}</sheets></workbook>"#
    );
    let links = format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{links}<Relationship Id="rId90" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#
    );
    // Style 0 is plain, 1 a date, 2 a date with a time.
    let styles = r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cellXfs count="3"><xf numFmtId="0"/><xf numFmtId="14" applyNumberFormat="1"/><xf numFmtId="22" applyNumberFormat="1"/></cellXfs></styleSheet>"#;
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", b"<Types/>"),
        ("_rels/.rels", rels.as_bytes()),
        ("xl/workbook.xml", workbook.as_bytes()),
        ("xl/_rels/workbook.xml.rels", links.as_bytes()),
        ("xl/styles.xml", styles.as_bytes()),
    ];
    entries.extend(parts.iter().map(|(name, xml)| (name.as_str(), xml.as_bytes())));
    zip(&entries)
}

/// A cell with its text in place.
pub fn cell(position: &str, text: &str) -> String {
    format!(r#"<c r="{position}" t="inlineStr"><is><t>{text}</t></is></c>"#)
}

pub fn ods(table: &str) -> Vec<u8> {
    let content = format!(
        r#"<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:spreadsheet>{table}</office:spreadsheet></office:body></office:document-content>"#
    );
    zip(&[
        ("mimetype", b"application/vnd.oasis.opendocument.spreadsheet"),
        ("META-INF/manifest.xml", br#"<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"/>"#),
        ("content.xml", content.as_bytes()),
    ])
}

/// A PDF from the bodies of its objects, numbered from 1. Object 1 is the catalogue.
pub fn pdf(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut file = b"%PDF-1.7\n".to_vec();
    let mut starts = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        starts.push(file.len());
        file.extend(format!("{} 0 obj\n", i + 1).bytes());
        file.extend(body);
        file.extend(b"\nendobj\n");
    }
    let table = file.len();
    file.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for start in starts {
        file.extend(format!("{start:010} 00000 n \n").bytes());
    }
    file.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );
    file
}

pub fn stream(dict: &str, content: &[u8]) -> Vec<u8> {
    let mut body = format!("<< {dict} /Length {} >>\nstream\n", content.len()).into_bytes();
    body.extend(content);
    body.extend(b"\nendstream");
    body
}

/// A PDF of one page in Helvetica (as F1), with more objects from number 6 on.
pub fn one_page(resources: &str, content: &[u8], more: &[Vec<u8>]) -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 5 0 R /Resources << /Font << /F1 4 0 R >> {resources} >> >>").into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        stream("", content),
    ];
    objects.extend(more.iter().cloned());
    pdf(&objects)
}

pub fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/extract/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// A container file of the older Office formats (sectors of 512 bytes) with one stream.
pub fn compound(name: &str, content: &[u8]) -> Vec<u8> {
    // Shorter streams live in a second structure; padding keeps this one simple.
    let mut content = content.to_vec();
    content.resize(content.len().max(4096).next_multiple_of(512), 0);
    let sectors = (content.len() / 512) as u32;
    let (free, end) = (0xFFFF_FFFFu32, 0xFFFF_FFFEu32);

    let mut file = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    file.extend([0u8; 16]);
    for half in [0x3Eu16, 3, 0xFFFE, 9, 6, 0, 0, 0] {
        file.extend(half.to_le_bytes());
    }
    // Directory sectors, table sectors, first directory sector, transaction, mini stream cutoff,
    // first mini table, its count, first extra table sector, its count, then the table sectors.
    for word in [0u32, 1, 1, 0, 4096, end, 0, end, 0, 0] {
        file.extend(word.to_le_bytes());
    }
    file.resize(512, 0xFF);

    let mut table = vec![0xFFFF_FFFDu32, end];
    table.extend((0..sectors).map(|i| if i + 1 == sectors { end } else { i + 3 }));
    table.resize(128, free);
    file.extend(table.iter().flat_map(|entry| entry.to_le_bytes()));

    let mut directory = compound_entry("Root Entry", 5, 1, end, 0);
    directory.extend(compound_entry(name, 2, free, 2, content.len() as u32));
    directory.resize(512, 0);
    file.extend(directory);
    file.extend(content);
    file
}

fn compound_entry(name: &str, kind: u8, child: u32, start: u32, size: u32) -> Vec<u8> {
    let mut entry: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let length = entry.len() as u16 + 2;
    entry.resize(64, 0);
    entry.extend(length.to_le_bytes());
    entry.extend([kind, 1]);
    for word in [0xFFFF_FFFFu32, 0xFFFF_FFFF, child] {
        entry.extend(word.to_le_bytes());
    }
    entry.resize(116, 0);
    entry.extend(start.to_le_bytes());
    entry.extend(size.to_le_bytes());
    entry.resize(128, 0);
    entry
}

/// An Excel 97 workbook with one sheet of text and number cells.
pub fn xls(sheet: &str, cells: &[(u16, u16, &str)], numbers: &[(u16, u16, f64)]) -> Vec<u8> {
    fn record(id: u16, data: &[u8]) -> Vec<u8> {
        let mut record = id.to_le_bytes().to_vec();
        record.extend((data.len() as u16).to_le_bytes());
        record.extend(data);
        record
    }
    let wide = |text: &str| -> Vec<u8> { text.encode_utf16().flat_map(u16::to_le_bytes).collect() };
    let start = |kind: u16| -> Vec<u8> {
        [0x0600, kind, 0, 0x07CC, 0, 0, 0, 0].iter().flat_map(|half: &u16| half.to_le_bytes()).collect()
    };
    let sheet_record = |at: u32| {
        let mut data = at.to_le_bytes().to_vec();
        data.extend([0, 0, sheet.encode_utf16().count() as u8, 1]);
        data.extend(wide(sheet));
        record(0x0085, &data)
    };
    let globals = |sheet_record: Vec<u8>| {
        let mut book = record(0x0809, &start(5));
        book.extend(record(0x0042, &1200u16.to_le_bytes()));
        book.extend(record(0x00E0, &[0; 20]));
        book.extend(sheet_record);
        book.extend(record(0x000A, &[]));
        book
    };
    let length = globals(sheet_record(0)).len() as u32;
    let mut book = globals(sheet_record(length));
    book.extend(record(0x0809, &start(0x10)));
    for (row, column, text) in cells {
        let mut data: Vec<u8> = [*row, *column, 0, text.encode_utf16().count() as u16]
            .iter()
            .flat_map(|half| half.to_le_bytes())
            .collect();
        data.push(1);
        data.extend(wide(text));
        book.extend(record(0x0204, &data));
    }
    for (row, column, number) in numbers {
        let mut data: Vec<u8> = [*row, *column, 0].iter().flat_map(|half| half.to_le_bytes()).collect();
        data.extend(number.to_le_bytes());
        book.extend(record(0x0203, &data));
    }
    book.extend(record(0x000A, &[]));
    compound("Workbook", &book)
}

/// A message with files, as a mail server gives it.
pub fn message(files: &[(&str, &str, &[u8])]) -> Vec<u8> {
    use base64::Engine;
    let mut raw = "From: Lena Meyer <lena@example.com>\r\nSubject: Papers\r\nMIME-Version: 1.0\r\n\
                   Content-Type: multipart/mixed; boundary=\"cut\"\r\n\r\n\
                   --cut\r\nContent-Type: text/plain\r\n\r\nSee the files.\r\n"
        .to_string();
    for (name, mime, bytes) in files {
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        raw.push_str(&format!(
            "--cut\r\nContent-Type: {mime}; name=\"{name}\"\r\nContent-Disposition: attachment; filename=\"{name}\"\r\n\
             Content-Transfer-Encoding: base64\r\n\r\n{data}\r\n"
        ));
    }
    raw.push_str("--cut--\r\n");
    raw.into_bytes()
}

/// A database with one IMAP account and its inbox.
pub fn mailbox() -> hankomail_lib::db::Db {
    let conn = hankomail_lib::store::open_in_memory().unwrap();
    conn.execute_batch(
        "INSERT INTO accounts (id, address, display_name, kind) VALUES (1, 'katy@example.com', 'Katy', 'imap');
         INSERT INTO folders (id, account_id, path, name, role) VALUES (10, 1, 'INBOX', 'Inbox', 'inbox');",
    )
    .unwrap();
    std::sync::Arc::new(std::sync::Mutex::new(conn))
}

/// Files a message whose body is stored; the server has it under its id.
pub fn add(db: &hankomail_lib::db::Db, id: i64, date: i64, raw: &[u8]) {
    let mut conn = hankomail_lib::db::lock(db);
    conn.execute(
        "INSERT INTO messages (id, account_id, message_id, from_name, from_address, subject, date, size)
         VALUES (?1, 1, '<' || ?1 || '@example.com>', 'Lena Meyer', 'lena@example.com', 'Papers', ?2, ?3)",
        (id, date, raw.len() as i64),
    )
    .unwrap();
    conn.execute("INSERT INTO message_folders (message_id, folder_id, uid) VALUES (?1, 10, ?1)", [id]).unwrap();
    hankomail_lib::db::save_body(&mut conn, id, &hankomail_lib::parse::parse_body(raw)).unwrap();
}

/// The stored text of a message's files, and what became of each.
pub fn stored(db: &hankomail_lib::db::Db, id: i64) -> (Vec<String>, Vec<String>) {
    let conn = hankomail_lib::db::lock(db);
    let list = |sql: &str| -> Vec<String> {
        conn.prepare(sql).unwrap().query_map([id], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
    };
    (
        list("SELECT t.text FROM file_text t JOIN attachments a ON a.id = t.attachment_id WHERE a.message_id = ?1 ORDER BY t.id"),
        list("SELECT coalesce(text_status, 'none') FROM attachments WHERE message_id = ?1 ORDER BY id"),
    )
}

/// Bytes as the originals of a POP3 account are kept.
pub fn zlib(bytes: &[u8]) -> Vec<u8> {
    let mut packer = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    packer.write_all(bytes).unwrap();
    packer.finish().unwrap()
}
