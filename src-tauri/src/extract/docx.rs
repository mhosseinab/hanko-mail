//! Word files: the text of the document, its headers, footers and notes.

use super::archive::{self, Archive};
use super::markdown::Markdown;
use super::out::Out;
use super::{text, Limits, Status};
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::Reader;
use std::collections::HashMap;

/// The level of the heading that a style stands for, or 0 for a list, by the id of the style.
type Styles = HashMap<String, usize>;

pub fn read(bytes: &[u8], limits: &Limits, out: &mut Out) -> Result<(), Status> {
    let mut zip = archive::open(bytes)?;
    let main = main_part(&mut zip, limits)?;
    let folder = main.rsplit_once('/').map_or("", |(folder, _)| folder).to_string();
    let names = archive::names(&zip);
    let named = |name: &str| -> Vec<String> {
        let start = format!("{folder}/{name}");
        let mut found: Vec<String> =
            names.iter().filter(|file| file.starts_with(&start) && file.ends_with(".xml")).cloned().collect();
        found.sort();
        found
    };
    let mut parts = named("header");
    parts.push(main);
    for name in ["footnotes", "endnotes", "footer"] {
        parts.extend(named(name));
    }
    let styles = match archive::entry(&mut zip, &format!("{folder}/styles.xml"), limits)? {
        Some(xml) => styles(&text::decode(&xml, None))?,
        None => Styles::new(),
    };
    let mut document = Document {
        styles: &styles,
        markdown: Markdown::default(),
        skipped: 0,
        in_text: false,
        in_properties: false,
        pictures: Vec::new(),
    };
    for part in parts {
        let Some(xml) = archive::entry(&mut zip, &part, limits)? else {
            return Err(Status::Broken);
        };
        document.read(&text::decode(&xml, None), out)?;
    }
    out.add(None, &document.markdown.finish());
    Ok(())
}

/// The name of the main part. It is nearly always "word/document.xml", but not from every program.
fn main_part(zip: &mut Archive, limits: &Limits) -> Result<String, Status> {
    let links = archive::entry(zip, "_rels/.rels", limits)?.unwrap_or_default();
    let links = text::decode(&links, None);
    let mut reader = Reader::from_str(&links);
    loop {
        match reader.read_event().map_err(|_| Status::Broken)? {
            Event::Start(link) | Event::Empty(link) => {
                if attribute(&link, "Type").is_some_and(|kind| kind.ends_with("/officeDocument")) {
                    if let Some(target) = attribute(&link, "Target") {
                        return Ok(target.trim_start_matches('/').to_string());
                    }
                }
            }
            Event::Eof => return Ok("word/document.xml".to_string()),
            _ => {}
        }
    }
}

fn styles(xml: &str) -> Result<Styles, Status> {
    let mut styles = Styles::new();
    let mut id = String::new();
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event().map_err(|_| Status::Broken)? {
            Event::Start(tag) | Event::Empty(tag) => match tag.local_name().as_ref() {
                "style" => id = attribute(&tag, "styleId").unwrap_or_default(),
                "name" => {
                    let name = attribute(&tag, "val").unwrap_or_default().to_lowercase();
                    let level = name.strip_prefix("heading ").and_then(|level| level.parse().ok());
                    match name.as_str() {
                        "title" => styles.insert(id.clone(), 1),
                        _ if name.starts_with("list ") && name != "list paragraph" => styles.insert(id.clone(), 0),
                        _ => level.and_then(|level| styles.insert(id.clone(), level)),
                    };
                }
                _ => {}
            },
            Event::Eof => return Ok(styles),
            _ => {}
        }
    }
}

fn attribute(tag: &BytesStart, name: &str) -> Option<String> {
    let found = tag.attributes().flatten().find(|attribute| attribute.key.local_name().as_ref() == name)?;
    quick_xml::escape::unescape(&found.value).ok().map(|value| value.into_owned())
}

struct Document<'a> {
    styles: &'a Styles,
    markdown: Markdown,
    /// How many elements deep inside one whose text is left out.
    skipped: usize,
    in_text: bool,
    in_properties: bool,
    /// For each open picture, whether a text box was found in it.
    pictures: Vec<bool>,
}

impl Document<'_> {
    fn read(&mut self, xml: &str, out: &mut Out) -> Result<(), Status> {
        let mut reader = Reader::from_str(xml);
        let mut depth = 0usize;
        for count in 0usize.. {
            if count % 1024 == 0 && out.stop(self.markdown.len()) {
                break;
            }
            match reader.read_event().map_err(|_| Status::Broken)? {
                Event::Start(tag) => {
                    depth += 1;
                    if self.skipped > 0 || is_left_out(tag.local_name().as_ref()) {
                        self.skipped += 1;
                    } else {
                        self.start(&tag);
                    }
                }
                Event::Empty(tag) if self.skipped == 0 => {
                    self.start(&tag);
                    self.end(tag.local_name().as_ref());
                }
                Event::End(tag) => {
                    depth = depth.saturating_sub(1);
                    if self.skipped > 0 {
                        self.skipped -= 1;
                    } else {
                        self.end(tag.local_name().as_ref());
                    }
                }
                Event::Text(text) if self.in_text => self.markdown.push(&text.xml10_content()),
                Event::CData(text) if self.in_text => self.markdown.push(&text.xml10_content()),
                Event::GeneralRef(name) => {
                    let c = character(&name)?;
                    if self.in_text {
                        self.markdown.push(c.encode_utf8(&mut [0; 4]));
                    }
                }
                // Word never writes one. It could define entities that grow or point elsewhere.
                Event::DocType(_) => return Err(Status::Broken),
                Event::Eof if depth > 0 => return Err(Status::Broken),
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(())
    }

    fn start(&mut self, tag: &BytesStart) {
        match tag.local_name().as_ref() {
            "pPr" => self.in_properties = true,
            "pStyle" => match attribute(tag, "val").and_then(|id| self.styles.get(&id)) {
                Some(0) => self.markdown.item(0),
                Some(level) => self.markdown.heading(*level),
                None => {}
            },
            "ilvl" if self.in_properties && !self.markdown.is_heading() => {
                let depth = attribute(tag, "val").and_then(|level| level.parse().ok()).unwrap_or(0);
                self.markdown.item(depth);
            }
            // A list number of 0 takes the paragraph out of the list.
            "numId" if self.in_properties && attribute(tag, "val").as_deref() == Some("0") => self.markdown.no_item(),
            _ if self.in_properties => {}
            "t" => self.in_text = true,
            "p" => self.markdown.start_block(),
            "tab" | "ptab" => self.markdown.push(" "),
            "br" | "cr" => self.markdown.line_break(),
            "noBreakHyphen" => self.markdown.push("-"),
            "tbl" => self.markdown.start_table(),
            "drawing" | "pict" | "object" => self.pictures.push(false),
            "txbxContent" => {
                if let Some(boxed) = self.pictures.last_mut() {
                    *boxed = true;
                }
                self.markdown.start_block();
            }
            _ => {}
        }
    }

    fn end(&mut self, name: &str) {
        match name {
            "pPr" => self.in_properties = false,
            "t" => self.in_text = false,
            "p" => self.markdown.end_block(),
            "tc" => self.markdown.end_cell(),
            "tr" => self.markdown.end_row(),
            "tbl" => self.markdown.end_table(),
            "drawing" | "pict" | "object" if self.pictures.pop() == Some(false) => self.markdown.push("[picture]"),
            _ => {}
        }
    }
}

/// Deleted text, field codes, and the second copy of a drawing for older programs.
fn is_left_out(name: &str) -> bool {
    matches!(name, "del" | "moveFrom" | "delText" | "instrText" | "delInstrText" | "Fallback")
}

fn character(name: &BytesRef) -> Result<char, Status> {
    if let Some(c) = name.resolve_char_ref().map_err(|_| Status::Broken)? {
        return Ok(c);
    }
    match name.xml10_content().as_ref() {
        "amp" => Ok('&'),
        "lt" => Ok('<'),
        "gt" => Ok('>'),
        "quot" => Ok('"'),
        "apos" => Ok('\''),
        _ => Err(Status::Broken),
    }
}
