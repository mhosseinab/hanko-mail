//! Finds out what a file is: first from its content, then from its name, last from its mime type.

use super::{archive, text, Limits, Status};

#[derive(Debug, PartialEq)]
pub enum Kind {
    Pdf,
    Docx,
    Sheet(Format),
    Html,
    Csv,
    Text,
}

#[derive(Debug, PartialEq)]
pub enum Format {
    Xlsx,
    Xls,
    Ods,
}

pub fn of(name: &str, mime: &str, bytes: &[u8], limits: &Limits) -> Result<Kind, Status> {
    let claim = claim(name, mime);
    let head = &bytes[..bytes.len().min(1024)];
    if head.starts_with(b"%PDF-") || (claim == "pdf" && contains(head, b"%PDF-")) {
        return Ok(Kind::Pdf);
    }
    if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") {
        return of_zip(bytes, limits);
    }
    if head.starts_with(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1") {
        return of_compound(bytes);
    }
    if text::is_binary(bytes) || head.starts_with(b"{\\rtf") {
        return Err(if matches!(claim, "pdf" | "docx" | "xlsx" | "ods") { Status::Broken } else { Status::Unsupported });
    }
    match claim {
        "txt" => Ok(Kind::Text),
        "csv" => Ok(Kind::Csv),
        "html" => Ok(Kind::Html),
        _ if looks_like_html(bytes) => Ok(Kind::Html),
        // Many programs save a list with tabs under the name of an Excel file.
        "xls" if head.contains(&b'\t') => Ok(Kind::Csv),
        "pdf" | "docx" | "xlsx" | "xls" | "ods" => Err(Status::Broken),
        _ => Err(Status::Unsupported),
    }
}

/// Whether a file is shown as a web page.
pub fn is_web_page(name: &str, mime: &str) -> bool {
    claim(name, mime) == "html"
}

/// What the name says the file is, or the mime type when the name says nothing.
fn claim(name: &str, mime: &str) -> &'static str {
    match extension(name).as_str() {
        "pdf" => "pdf",
        "docx" | "docm" => "docx",
        "xlsx" | "xlsm" => "xlsx",
        "xls" => "xls",
        "ods" => "ods",
        "htm" | "html" | "xhtml" => "html",
        "csv" | "tsv" => "csv",
        "txt" | "text" | "md" | "markdown" | "log" => "txt",
        _ => match mime.split(';').next().unwrap_or("").trim().to_ascii_lowercase().as_str() {
            "application/pdf" => "pdf",
            "text/html" | "application/xhtml+xml" => "html",
            "text/csv" | "text/tab-separated-values" => "csv",
            // Another ending, as in "page.xml", tells more than this general type.
            "text/plain" | "text/markdown" => "txt",
            _ => "",
        },
    }
}

/// Files that carry nothing to read: pictures, sound and video, signatures and keys, calendar and
/// contact files. By the ending of the name, and by type.
const NOTHING: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "heic", "heif", "tif", "tiff", "ico", "avif", "mp3", "wav",
    "ogg", "m4a", "aac", "flac", "opus", "wma", "amr", "mp4", "mov", "avi", "mkv", "webm", "wmv", "m4v", "3gp", "mpg",
    "mpeg", "p7s", "p7m", "p7c", "asc", "sig", "pgp", "gpg", "ics", "ifb", "vcf", "vcard",
];
const NOTHING_TYPES: &[&str] = &[
    "image/", "audio/", "video/", "application/pkcs7-", "application/x-pkcs7-", "application/pgp-", "text/calendar",
    "text/vcard", "text/x-vcard", "text/directory",
];

/// What is known of a file before it is read: `waiting` when its text can be read, `nothing` when
/// it carries none, else why it will not be read. The name decides when its ending is a known one,
/// as many files arrive under a general type.
pub fn first_status(name: &str, mime: &str, size: i64) -> &'static str {
    let mime = mime.trim().to_ascii_lowercase();
    let ending = extension(name);
    if NOTHING.contains(&ending.as_str())
        || (claim(name, "").is_empty() && NOTHING_TYPES.iter().any(|start| mime.starts_with(start)))
    {
        "nothing"
    } else if claim(name, &mime).is_empty() {
        Status::Unsupported.name()
    } else if size > Limits::default().file_bytes as i64 {
        Status::TooLarge.name()
    } else {
        "waiting"
    }
}

fn extension(name: &str) -> String {
    name.rsplit_once('.').map_or("", |(_, end)| end).trim().to_ascii_lowercase()
}

fn of_zip(bytes: &[u8], limits: &Limits) -> Result<Kind, Status> {
    let mut zip = archive::open(bytes)?;
    let names = archive::names(&zip);
    let has = |start: &str| names.iter().any(|name| name.starts_with(start));
    let kind = if has("word/") {
        Kind::Docx
    } else if has("xl/workbook.xml") {
        Kind::Sheet(Format::Xlsx)
    } else if has("content.xml") && has("mimetype") {
        let mime = archive::entry(&mut zip, "mimetype", limits)?.unwrap_or_default();
        if !mime.starts_with(b"application/vnd.oasis.opendocument.spreadsheet") {
            return Err(Status::Unsupported);
        }
        Kind::Sheet(Format::Ods)
    } else {
        return Err(Status::Unsupported);
    };
    archive::check(&mut zip, bytes.len(), limits)?;
    Ok(kind)
}

/// The container of the older Office formats, also used around a newer file with a password. Its
/// directory has entries of 128 bytes that start with a name in UTF-16.
fn of_compound(bytes: &[u8]) -> Result<Kind, Status> {
    let has = |name: &str| {
        let name: Vec<u8> = name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        bytes.chunks(128).any(|entry| entry.starts_with(&name))
    };
    if has("EncryptedPackage") {
        Err(Status::Locked)
    } else if has("Workbook") || has("Book") {
        Ok(Kind::Sheet(Format::Xls))
    } else {
        Err(Status::Unsupported)
    }
}

fn looks_like_html(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]).to_ascii_lowercase();
    let start = head.trim_start_matches('\u{FEFF}').trim_start();
    ["<!doctype html", "<html", "<head", "<body", "<table", "<meta"].iter().any(|tag| start.starts_with(tag))
}

fn contains(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

#[cfg(test)]
mod tests {
    use super::first_status;

    #[test]
    fn a_name_or_a_type_says_whether_a_file_will_be_read() {
        let general = "application/octet-stream";
        for (name, mime, status) in [
            ("report.pdf", "application/pdf", "waiting"),
            ("REPORT.PDF", general, "waiting"),
            ("no ending", "application/pdf; name=x", "waiting"),
            ("offer.docx", general, "waiting"),
            ("prices.xlsx", general, "waiting"),
            ("old.xls", "application/vnd.ms-excel", "waiting"),
            ("sheet.ods", general, "waiting"),
            ("list.csv", "text/plain", "waiting"),
            ("notes.md", general, "waiting"),
            ("page.html", "text/html", "waiting"),
            // The name decides over a type that does not fit.
            ("scan.pdf", "image/png", "waiting"),
            ("photo.jpg", general, "nothing"),
            ("photo", "image/heic", "nothing"),
            ("voice.m4a", general, "nothing"),
            ("film.mp4", "video/mp4", "nothing"),
            ("smime.p7s", general, "nothing"),
            ("smime.p7m", "application/pkcs7-mime", "nothing"),
            ("attachment", "application/x-pkcs7-signature", "nothing"),
            ("signature.asc", "application/pgp-signature", "nothing"),
            ("signature.asc", "text/plain", "nothing"),
            ("file.sig", general, "nothing"),
            ("invite.ics", "text/plain", "nothing"),
            ("attachment", "text/calendar; method=REQUEST", "nothing"),
            ("lena.vcf", general, "nothing"),
            ("old.doc", "application/msword", "unsupported"),
            ("slides.pptx", general, "unsupported"),
            ("files.zip", "application/zip", "unsupported"),
            ("attachment", general, "unsupported"),
            ("attachment", "message/rfc822", "unsupported"),
        ] {
            assert_eq!(first_status(name, mime, 1000), status, "{name}, {mime}");
        }
        assert_eq!(first_status("big.pdf", "application/pdf", 25 * 1024 * 1024 + 1), "too-large");
        assert_eq!(first_status("big.mp4", "video/mp4", 25 * 1024 * 1024 + 1), "nothing");
    }
}
