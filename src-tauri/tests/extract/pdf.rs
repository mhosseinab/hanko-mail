//! Text quality of PDF files from different programs, and of small hand-written ones.

use super::common::*;
use hankomail_lib::extract::{read, FileText, Status};

fn pages(file: &FileText) -> Vec<(u32, &str)> {
    file.parts.iter().map(|part| (part.page.unwrap(), part.text.as_str())).collect()
}

fn only_page(bytes: &[u8]) -> String {
    let file = read("a.pdf", "application/pdf", bytes);
    assert_eq!(file.status, Status::Read);
    assert_eq!(file.parts.len(), 1);
    file.parts[0].text.clone()
}

#[test]
fn chromium_keeps_page_numbers_umlauts_lines_and_table_rows() {
    let file = read("a.pdf", "", &fixture("chromium.pdf"));
    assert_eq!(file.status, Status::Read);
    let pages = pages(&file);
    assert_eq!(pages.iter().map(|page| page.0).collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
    assert_eq!(
        pages[0].1,
        "Rechnung Nr. 2041\n\nSehr geehrte Frau Müller, die Größe der Straße beträgt 12 Meter. Übergabe am 14. März\nin Köln.\n\nThe quick brown fox jumps over the\nlazy dog, and the office staff offered\na final affidavit about the flight of\nthe efficient officer.\n\nArtikel\tMenge\tPreis\nSchrauben\t120\t14,50 EUR\nDübel groß\t80\t9,20 EUR"
    );
    assert_eq!(pages[4].1, "Schluss: Vielen Dank für Ihren Auftrag.");
}

#[test]
fn chromium_persian_reads_in_order_with_its_digits() {
    let file = read("a.pdf", "", &fixture("chromium.pdf"));
    assert_eq!(
        pages(&file)[1].1,
        "صورتحساب شماره ۲۰۴۱\n\nسلام مریم، جلسه روز دوشنبه ساعت ۱۰ برگزار می‌شود. لطفاً مبلغ ۲۵۰ یورو را تا پایان ماه پرداخت کنید."
    );
}

#[test]
fn chromium_arabic_reads_in_order_with_latin_words_inside() {
    let file = read("a.pdf", "", &fixture("chromium.pdf"));
    assert_eq!(
        pages(&file)[2].1,
        "مرحبا أحمد، الاجتماع يوم الاثنين الساعة 10 صباحا. يرجى دفع مبلغ 250 يورو إلى شركة Hanko GmbH قبل نهاية الشهر."
    );
}

#[test]
fn two_columns_are_read_one_after_the_other() {
    let file = read("a.pdf", "", &fixture("chromium.pdf"));
    let text = pages(&file)[3].1.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(text.contains("Left column goes on with more words about delivery terms and dates."));
    assert!(text.contains("goods on arrival. Right column begins with warranty matters."), "{text}");
}

#[test]
fn ghostscript_keeps_words_apart_and_whole() {
    let file = read("a.pdf", "", &fixture("groff.pdf"));
    assert_eq!(
        pages(&file),
        [
            (1, "The office staff offered a final affidavit about the flight. The delivery is due on Monday and the price is 250 euros for\nall AVAILABLE Tokens."),
            (2, "Second page with other words.")
        ]
    );
}

#[test]
fn cairo_persian_reads_in_order() {
    assert_eq!(
        only_page(&fixture("cairo.pdf")),
        "سلام مریم، جلسه روز دوشنبه ساعت ۱۰ برگزار می‌شود. مبلغ ۲۵۰ یورو"
    );
}

#[test]
fn a_page_without_text_is_a_scan() {
    assert_eq!(read("a.pdf", "", &fixture("scan.pdf")).status, Status::Scan);
}

#[test]
fn a_password_locks_a_file_but_owner_rights_do_not() {
    assert_eq!(read("a.pdf", "", &fixture("locked.pdf")).status, Status::Locked);
    let free = read("a.pdf", "", &fixture("owner-only.pdf"));
    assert_eq!((free.status, free.parts.len()), (Status::Read, 2));
}

#[test]
fn moving_down_starts_a_line_and_moving_right_a_word_or_a_column() {
    let content = b"BT /F1 10 Tf 50 700 Td (Total) Tj 40 0 Td (250) Tj 100 0 Td (EUR) Tj -140 -12 Td (due) Tj 0 -40 Td (Monday) Tj ET
        BT /F1 10 Tf 50 600 Td [(Wo) 20 (rd) -300 (next)] TJ ET";
    assert_eq!(only_page(&one_page("", content, &[])), "Total\t250\tEUR\ndue\n\nMonday\n\nWord next");
}

#[test]
fn text_inside_a_form_is_read() {
    let form = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 600 800] /Resources << /Font << /F9 4 0 R >> >>",
        b"BT /F9 10 Tf 50 650 Td (Inside) Tj ET",
    );
    let content = b"BT /F1 10 Tf 50 700 Td (Before) Tj ET /X1 Do BT /F1 10 Tf 50 600 Td (After) Tj ET";
    let file = one_page("/XObject << /X1 6 0 R >>", content, &[form]);
    assert_eq!(only_page(&file), "Before\n\nInside\n\nAfter");
}

#[test]
fn upright_and_turned_text_do_not_mix() {
    let content = b"BT /F1 10 Tf 50 700 Td (Level) Tj ET BT /F1 10 Tf 0 1 -1 0 20 300 Tm (Turned) Tj 60 0 Td (text) Tj ET";
    assert_eq!(only_page(&one_page("", content, &[])), "Level\nTurned\ttext");
}

#[test]
fn a_page_without_text_among_others_stays_in_the_list() {
    let file = pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Contents 6 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream("", b"BT /F1 10 Tf (Two) Tj ET"),
    ]);
    assert_eq!(pages(&read("a.pdf", "", &file)), [(1, ""), (2, "Two")]);
}

#[test]
fn brackets_numbers_and_addresses_keep_their_place_in_right_to_left_lines() {
    let source = String::from_utf8(fixture("rtl.html")).unwrap();
    let wanted: Vec<&str> = source.lines().filter_map(|line| line.strip_prefix("<p>")?.strip_suffix("</p>")).collect();
    assert_eq!(wanted.len(), 10);
    let file = read("a.pdf", "", &fixture("rtl.pdf"));
    assert_eq!(file.parts[0].text.lines().collect::<Vec<_>>(), wanted);
}

#[test]
fn one_unknown_glyph_name_does_not_spoil_the_others() {
    let font = b"<< /Type /Font /Subtype /Type1 /BaseFont /ABCDEF+CMR10 /FirstChar 1 /LastChar 7 /Widths [500 500 500 800 500 500 500]
        /Encoding << /Type /Encoding /Differences [1 /.notdef /adieresis /uni00FC /ffi /germandbls /nonsense /c.alt] >> >>";
    let content = b"BT /F2 10 Tf 50 700 Td <01020304050607> Tj ET";
    let file = page_with_font(content, font, &[]);
    // The glyph that is lost leaves a gap.
    assert_eq!(only_page(&file), "\u{e4}\u{fc}ffi\u{df} c");
}

#[test]
fn a_heading_drawn_twice_to_look_bold_is_read_once() {
    let content = b"BT /F1 10 Tf 50 700 Td (Hello all) Tj 0.3 0 Td (Hello all) Tj ET";
    assert_eq!(only_page(&one_page("", content, &[])), "Hello all");
}

#[test]
fn an_accent_drawn_by_itself_belongs_to_its_letter() {
    let map = stream("", b"begincmap\n1 begincodespacerange\n<00> <FF>\nendcodespacerange\n2 beginbfchar\n<01> <0075>\n<02> <0308>\nendbfchar\nendcmap");
    let font = b"<< /Type /Font /Subtype /Type1 /BaseFont /Made /FirstChar 1 /LastChar 2 /Widths [500 300] /ToUnicode 7 0 R >>";
    let content = b"BT /F2 10 Tf 50 700 Td (\\002) Tj -1 0 Td (\\001) Tj ET";
    let file = page_with_font(content, font, &[map]);
    assert_eq!(only_page(&file), "u\u{308}");
}

#[test]
fn letters_that_the_file_does_not_explain_are_not_guessed() {
    let font = b"<< /Type /Font /Subtype /Type0 /BaseFont /Made /Encoding /Identity-H /DescendantFonts [<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Made /DW 500 >>] >>";
    let file = page_with_font(b"BT /F2 10 Tf 50 700 Td <004100420043> Tj ET", font, &[]);
    let file = read("a.pdf", "", &file);
    assert_eq!((file.status, file.parts.len()), (Status::Scan, 0));
}

/// One page as `one_page` makes it, with a second font (F2) as object 6.
fn page_with_font(content: &[u8], font: &[u8], more: &[Vec<u8>]) -> Vec<u8> {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 5 0 R /Resources << /Font << /F1 4 0 R /F2 6 0 R >> >> >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        stream("", content),
        font.to_vec(),
    ];
    objects.extend(more.iter().cloned());
    pdf(&objects)
}

#[test]
fn a_font_that_is_not_in_the_file_keeps_its_own_widths() {
    let font = format!(
        "<< /Type /Font /Subtype /TrueType /BaseFont /Calibri /Encoding /WinAnsiEncoding /FirstChar 32 /LastChar 255 /Widths [{}]
        /FontDescriptor << /Type /FontDescriptor /FontName /Calibri /Flags 32 >> >>",
        "520 ".repeat(224)
    );
    let content = b"BT /F2 12 Tf 50 700 Td (Gr\\366\\337e \\374ber 12,50 \\200 f\\374r M\\374ller) Tj ET";
    let file = page_with_font(content, font.as_bytes(), &[]);
    assert_eq!(only_page(&file), "Größe über 12,50 € für Müller");
}

#[test]
fn chinese_in_an_older_encoding_is_read_without_the_font() {
    let font = b"<< /Type /Font /Subtype /Type0 /BaseFont /SimSun /Encoding /GBK-EUC-H /DescendantFonts [<< /Type /Font /Subtype /CIDFontType2
        /BaseFont /SimSun /DW 1000 /CIDSystemInfo << /Registry (Adobe) /Ordering (GB1) /Supplement 0 >> >>] >>";
    let content = b"BT /F2 12 Tf 50 700 Td <BACFCDACB1E0BAC5> Tj ET";
    assert_eq!(only_page(&page_with_font(content, font, &[])), "合同编号");
}

#[test]
fn a_phone_number_after_persian_letters_keeps_its_order() {
    assert!(only_page(&fixture("letter-fa.pdf")).contains("۰۲۱-۸۸۷۷۶۶۵۵"), "{}", only_page(&fixture("letter-fa.pdf")));
}

#[test]
fn brackets_that_the_file_already_gives_as_read_stay() {
    let text = only_page(&fixture("receipt-fa.pdf"));
    assert!(text.contains("(مشهد)"), "{text}");
}

#[test]
fn a_drawn_font_without_meanings_is_read_by_its_codes() {
    let font = b"<< /Type /Font /Subtype /Type3 /FontBBox [0 0 600 600] /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 72 /LastChar 105
        /Widths [600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600 600]
        /CharProcs << /a72 7 0 R /a105 7 0 R >> /Encoding << /Type /Encoding /Differences [72 /a72 105 /a105] >> >>";
    let letter = stream("", b"600 0 d0 0 0 500 500 re f");
    let content = b"BT /F2 10 Tf 50 700 Td (Hi) Tj ET";
    assert_eq!(only_page(&page_with_font(content, font, &[letter])), "Hi");
}

#[test]
fn a_page_with_endless_letters_gives_the_first_part_of_them() {
    let content = format!("BT /F1 1 Tf 50 700 Td {} ET", "(ab ab ab ab ab ab ab ) Tj ".repeat(12_000));
    let file = read("a.pdf", "", &one_page("", content.as_bytes(), &[]));
    assert_eq!(file.status, Status::Partial);
    let letters = file.parts[0].text.chars().count();
    assert!((100_000..=201_000).contains(&letters), "{letters}");
}

#[test]
fn hidden_text_counts_only_over_a_picture() {
    let hidden = b"BT /F1 10 Tf 50 700 Td (Seen) Tj 3 Tr 0 -50 Td (Hidden) Tj ET /P Do";
    assert_eq!(only_page(&one_page("", hidden, &[])), "Seen");
    let picture = stream("/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8", b"x");
    assert_eq!(only_page(&one_page("/XObject << /P 6 0 R >>", hidden, &[picture])), "Seen\n\nHidden");
}
