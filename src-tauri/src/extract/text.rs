//! Plain text and CSV, and the decoding that the other formats share.

use super::markdown::row;
use super::out::Out;
use super::Status;
use encoding_rs::{Encoding, UTF_16BE, UTF_16LE, WINDOWS_1252};
use std::borrow::Cow;

/// By the mark at the start, else UTF-8 if the bytes are that, else the encoding the file declares,
/// else Windows-1252.
pub fn decode<'a>(bytes: &'a [u8], declared: Option<&'static Encoding>) -> Cow<'a, str> {
    if let Some((encoding, mark)) = Encoding::for_bom(bytes) {
        return encoding.decode_without_bom_handling(&bytes[mark..]).0;
    }
    if let Some(encoding) = unmarked_utf16(bytes) {
        return encoding.decode_without_bom_handling(bytes).0;
    }
    if let (Ok(text), false) = (std::str::from_utf8(bytes), declared.is_some() && bytes.is_ascii()) {
        return Cow::Borrowed(text);
    }
    declared.unwrap_or(WINDOWS_1252).decode_without_bom_handling(bytes).0
}

/// Western text in UTF-16 has a zero in every other byte.
fn unmarked_utf16(bytes: &[u8]) -> Option<&'static Encoding> {
    let head = &bytes[..bytes.len().min(4096)];
    let zeros = |from: usize| head.iter().skip(from).step_by(2).filter(|byte| **byte == 0).count();
    let (even, odd, pairs) = (zeros(0), zeros(1), head.len() / 2);
    match () {
        _ if pairs < 2 => None,
        _ if odd * 2 > pairs && even == 0 => Some(UTF_16LE),
        _ if even * 2 > pairs && odd == 0 => Some(UTF_16BE),
        _ => None,
    }
}

pub fn is_binary(bytes: &[u8]) -> bool {
    if Encoding::for_bom(bytes).is_some() || unmarked_utf16(bytes).is_some() {
        return false;
    }
    let head = &bytes[..bytes.len().min(8192)];
    let odd = head.iter().filter(|byte| **byte < 32 && !matches!(**byte, b'\t' | b'\n' | b'\r' | 12 | 27)).count();
    head.contains(&0) || odd * 20 > head.len()
}

pub fn read_plain(bytes: &[u8], out: &mut Out) -> Result<(), Status> {
    let text = decode(bytes, None).replace("\r\n", "\n").replace('\r', "\n").replace('\0', "");
    out.add(None, text.trim_end());
    Ok(())
}

pub fn read_csv(bytes: &[u8], out: &mut Out) -> Result<(), Status> {
    let text = decode(bytes, None);
    let (separator, body) = separator(&text);
    let mut rows = String::new();
    let mut cells: Vec<String> = vec![String::new()];
    let mut quoted = false;
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        let cell = cells.last_mut().expect("there is always a cell");
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            _ if quoted => cell.push(c),
            '\n' => {
                push_row(&mut rows, &cells);
                cells = vec![String::new()];
                if out.stop(rows.len()) {
                    break;
                }
            }
            _ if c == separator => cells.push(String::new()),
            _ => cell.push(c),
        }
    }
    push_row(&mut rows, &cells);
    out.add(None, &rows);
    Ok(())
}

fn push_row(rows: &mut String, cells: &[String]) {
    let row = row(cells);
    if !rows.is_empty() && !row.is_empty() {
        rows.push('\n');
    }
    rows.push_str(&row);
}

/// The separator, and the text without the line in which Excel may name it.
fn separator(text: &str) -> (char, &str) {
    let first = text.lines().find(|line| !line.trim().is_empty()).unwrap_or("");
    if let Some(named) = first.strip_prefix("sep=").and_then(|rest| rest.chars().next()) {
        let rest = text.split_once('\n').map_or("", |(_, rest)| rest);
        return (named, rest);
    }
    let mut quoted = false;
    let mut counts = [(',', 0), ('\t', 0), (';', 0)];
    for c in first.chars() {
        quoted ^= c == '"';
        for (separator, count) in &mut counts {
            *count += usize::from(!quoted && c == *separator);
        }
    }
    let best = counts.iter().max_by_key(|(_, count)| *count).expect("three counts");
    (best.0, text)
}
