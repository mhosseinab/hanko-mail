//! Reading the formats other than PDF.

use super::common::*;
use hankomail_lib::extract::{read, Status};

/// The text of a file that has to be read in full.
fn text(name: &str, mime: &str, bytes: &[u8]) -> String {
    let file = read(name, mime, bytes);
    assert_eq!(file.status, Status::Read);
    assert!(file.parts.iter().all(|part| part.page.is_none()));
    file.parts.iter().map(|part| part.text.as_str()).collect::<Vec<_>>().join("\n\n")
}

#[test]
fn docx_keeps_headings_lists_tables_and_pictures() {
    let styles = r#"<w:styles xmlns:w="x"><w:style w:styleId="berschrift1"><w:name w:val="heading 1"/></w:style></w:styles>"#;
    let body = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="berschrift1"/></w:pPr><w:r><w:t>Angebot</w:t></w:r></w:p>
        {}<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Erster Punkt</w:t></w:r></w:p>
        <w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Darunter</w:t></w:r></w:p>
        <w:tbl><w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr><w:tr><w:tc>{}{}</w:tc><w:tc>{}</w:tc></w:tr></w:tbl>
        <w:p><w:r><w:drawing><a/></w:drawing></w:r></w:p>"#,
        paragraph("Größe &amp; Preis"),
        paragraph("Artikel"),
        paragraph("Menge"),
        paragraph("Dübel"),
        paragraph("groß"),
        paragraph("80"),
    );
    assert_eq!(
        text("a.docx", "", &docx(&body, &[("word/styles.xml", styles)])),
        "# Angebot\n\nGröße & Preis\n\n- Erster Punkt\n  - Darunter\n\n| Artikel | Menge |\n| Dübel groß | 80 |\n\n[picture]"
    );
}

#[test]
fn docx_keeps_persian_and_arabic_in_reading_order() {
    let body = paragraph("مبلغ ۲۵۰ یورو پرداخت می‌شود") + &paragraph("الاجتماع الساعة 10");
    assert_eq!(text("a.docx", "", &docx(&body, &[])), "مبلغ ۲۵۰ یورو پرداخت می‌شود\n\nالاجتماع الساعة 10");
}

#[test]
fn docx_joins_the_runs_of_a_word_and_skips_deleted_text_and_fields() {
    let body = r#"<w:p><w:r><w:t>Zah</w:t></w:r><w:ins><w:r><w:t>lung</w:t></w:r></w:ins><w:del><w:r><w:delText>weg</w:delText></w:r></w:del>
        <w:r><w:tab/><w:t>in</w:t><w:br/><w:t>30 Tagen</w:t><w:instrText>PAGE</w:instrText></w:r></w:p>"#;
    assert_eq!(text("a.docx", "", &docx(body, &[])), "Zahlung in\n30 Tagen");
}

#[test]
fn docx_reads_headers_footers_and_notes_and_a_text_box_once() {
    let part = |text: &str| format!(r#"<w:x xmlns:w="x">{}</w:x>"#, paragraph(text));
    let body = format!(
        r#"<w:p><w:r><w:t>Vor</w:t></w:r><w:r><mc:AlternateContent xmlns:mc="m"><mc:Choice><w:drawing><w:txbxContent>{0}</w:txbxContent></w:drawing></mc:Choice><mc:Fallback><w:pict><w:txbxContent>{0}</w:txbxContent></w:pict></mc:Fallback></mc:AlternateContent></w:r></w:p>"#,
        paragraph("Im Kasten")
    );
    let more = [
        ("word/header1.xml", part("Kopf Nr. 7")),
        ("word/footer1.xml", part("Fuß")),
        ("word/footnotes.xml", part("Note")),
    ];
    let more: Vec<(&str, &str)> = more.iter().map(|(name, xml)| (*name, xml.as_str())).collect();
    let read = text("a.docx", "", &docx(&body, &more));
    for (word, times) in [("Kopf Nr. 7", 1), ("Vor", 1), ("Im Kasten", 1), ("Note", 1), ("Fuß", 1)] {
        assert_eq!(read.matches(word).count(), times, "{word} in {read:?}");
    }
}

#[test]
fn xlsx_gives_each_sheet_as_rows() {
    let rows = format!(
        r#"<row r="1">{}{}{}</row><row r="2">{}<c r="C2"><v>14.5</v></c></row><row r="4"><c r="A4" s="1"><v>51564</v></c><c r="B4" s="2"><v>51564.4375</v></c><c r="C4" t="b"><v>1</v></c><c r="D4"><f>A1+1</f><v>1190.0000000000002</v></c></row>"#,
        cell("A1", "Straße"),
        cell("B1", "مبلغ ۲۵۰"),
        cell("C1", "Preis"),
        cell("A2", "Köln"),
    );
    let file = read("a.xlsx", "", &xlsx(&[("Übersicht", &rows), ("Leer", "")]));
    assert_eq!(file.status, Status::Read);
    assert_eq!(file.parts.len(), 1, "a sheet without cells is left out");
    assert_eq!(
        file.parts[0].text,
        "## Übersicht\n\n| Straße | مبلغ ۲۵۰ | Preis |\n| Köln |  | 14.5 |\n| 2041-03-04 | 2041-03-04 10:30 | TRUE | 1190 |"
    );
}

#[test]
fn xls_is_read() {
    let file = xls("Blatt ä", &[(0, 0, "Größe"), (0, 1, "مبلغ")], &[(1, 0, 12.5), (1, 1, 250.0)]);
    assert_eq!(text("a.xls", "", &file), "## Blatt ä\n\n| Größe | مبلغ |\n| 12.5 | 250 |");
}

#[test]
fn ods_is_read() {
    let table = r#"<table:table table:name="Blatt"><table:table-row><table:table-cell office:value-type="string"><text:p>Größe</text:p></table:table-cell><table:table-cell office:value-type="float" office:value="12.5"><text:p>12,5</text:p></table:table-cell></table:table-row><table:table-row table:number-rows-repeated="1048570"><table:table-cell table:number-columns-repeated="16384"/></table:table-row></table:table>"#;
    assert_eq!(text("a.ods", "", &ods(table)), "## Blatt\n\n| Größe | 12.5 |");
}

#[test]
fn csv_finds_its_separator_and_keeps_quoted_cells_whole() {
    let file = "Artikel;Preis;Notiz\r\n\"Dübel; groß\";9,20;\"er sagte \"\"ja\"\"\nund ging\"\r\n\r\n";
    let rows = "| Artikel | Preis | Notiz |\n| Dübel; groß | 9,20 | er sagte \"ja\" und ging |";
    assert_eq!(text("a.csv", "", file.as_bytes()), rows);
    assert_eq!(text("a.csv", "", b"a,b\n1,\"2,5\"\n"), "| a | b |\n| 1 | 2,5 |");
    assert_eq!(text("a.tsv", "", b"a\tb\n1\t2\n"), "| a | b |\n| 1 | 2 |");
}

#[test]
fn text_is_decoded_by_its_mark_then_utf8_then_windows_1252() {
    assert_eq!(text("a.txt", "", "Grüße\r\nسلام".as_bytes()), "Grüße\nسلام");
    assert_eq!(text("a.txt", "", b"Gr\xFC\xDFe \x80"), "Grüße €");
    let utf16: Vec<u8> = "\u{FEFF}Grüße سلام".encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_eq!(text("a.txt", "", &utf16), "Grüße سلام");
    assert_eq!(text("a.md", "", b"# Title\n\n- one\n"), "# Title\n\n- one");
}

#[test]
fn html_becomes_simple_markdown_without_scripts_or_styles() {
    let page = r#"<!DOCTYPE html><html><head><title>Titel</title><style>p{color:red}</style></head><body>
        <h2>Gr&ouml;&szlig;e</h2><p>Ein <b>kurzer</b>
        Satz &amp; mehr.<br>Neue Zeile</p><script>alert("x")</script>
        <ul><li>eins</li><li>zwei</li></ul><img src="https://example.com/x.png">
        <table><tr><th>Artikel</th><th>Menge</th></tr><tr><td>Dübel</td><td><p>80</p></td></tr></table>
        <p>سلام مریم</p></body></html>"#;
    assert_eq!(
        text("a.html", "", page.as_bytes()),
        "## Größe\n\nEin kurzer Satz & mehr.\nNeue Zeile\n\n- eins\n- zwei\n\n[picture]\n\n| Artikel | Menge |\n| Dübel | 80 |\n\nسلام مریم"
    );
}

#[test]
fn html_follows_the_encoding_it_declares() {
    let page = b"<html><head><meta charset=\"iso-8859-15\"></head><body>10 \xA4</body></html>";
    assert_eq!(text("a.htm", "", page), "10 €");
}

#[test]
fn content_decides_over_a_wrong_name_or_type() {
    let pdf = read("a.txt", "text/plain", &fixture("chromium.pdf"));
    assert_eq!((pdf.status, pdf.parts[0].page), (Status::Read, Some(1)));
    let word = docx(&paragraph("Brief"), &[]);
    assert_eq!(text("a.pdf", "application/pdf", &word), "Brief");
    assert_eq!(text("a", "application/octet-stream", &word), "Brief");
    // Many programs save a web page or a list under the name of an Excel file.
    assert_eq!(text("a.xls", "", b"<html><table><tr><td>1</td></tr></table></html>"), "| 1 |");
    assert_eq!(text("a.xls", "application/vnd.ms-excel", b"a\tb\n1\t2\n"), "| a | b |\n| 1 | 2 |");
    assert_eq!(text("notes", "text/plain", b"hello"), "hello");
}

#[test]
fn other_files_are_unsupported_and_damaged_ones_broken() {
    let status = |name: &str, mime: &str, bytes: &[u8]| read(name, mime, bytes).status;
    assert_eq!(status("a.jpg", "image/jpeg", b"\xFF\xD8\xFF\xE0\0\x10JFIF"), Status::Unsupported);
    assert_eq!(status("a.txt", "text/plain", b"\x7FELF\x02\x01\x01\0\0\0\0"), Status::Unsupported);
    assert_eq!(status("a.zip", "", &zip(&[("a.txt", b"x")])), Status::Unsupported);
    assert_eq!(status("a.doc", "", &compound("WordDocument", b"x")), Status::Unsupported);
    assert_eq!(status("a.doc", "", b"{\\rtf1 hello}"), Status::Unsupported);
    assert_eq!(status("a.pdf", "application/pdf", b"hello"), Status::Broken);
    assert_eq!(status("a.docx", "", b"hello"), Status::Broken);
    assert_eq!(status("a.txt", "", b""), Status::Read);
    let word = docx(&paragraph("Brief"), &[]);
    assert_eq!(status("a.docx", "", &word[..word.len() / 2]), Status::Broken);
}

#[test]
fn an_office_file_with_a_password_is_locked() {
    assert_eq!(read("a.docx", "", &compound("EncryptedPackage", b"x")).status, Status::Locked);
    assert_eq!(read("a.xlsx", "", &compound("EncryptedPackage", b"x")).status, Status::Locked);
}
