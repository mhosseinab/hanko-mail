//! WebDAV 207 Multi-Status replies (RFC 4918 §13), read with limits: the reply comes from a server
//! the user named, so it is read as untrusted. No document type, no entities beyond XML's own and
//! numeric ones, at most 32 levels deep, 10 000 responses and 16 MiB.

use std::collections::HashMap;

use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;
use quick_xml::{NsReader, XmlVersion};

use crate::error::{Error, Result};

pub(crate) const DAV: &str = "DAV:";
pub(crate) const CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
pub(crate) const CALENDARSERVER: &str = "http://calendarserver.org/ns/";
pub(crate) const APPLE: &str = "http://apple.com/ns/ical/";

/// The most a reply may hold, before it is parsed.
pub(crate) const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_DEPTH: usize = 32;
const MAX_RESPONSES: usize = 10_000;
/// Every element of the document, so a reply of tiny elements cannot fill the memory.
const MAX_ELEMENTS: usize = 400_000;

/// An element: its namespace, local name, attributes (local name, value), text and children.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Element {
    pub ns: String,
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub text: String,
    pub children: Vec<Element>,
}

impl Element {
    fn is(&self, ns: &str, name: &str) -> bool {
        self.ns == ns && self.name == name
    }

    /// The first child with this name.
    pub(crate) fn child(&self, ns: &str, name: &str) -> Option<&Element> {
        self.children.iter().find(|c| c.is(ns, name))
    }

    /// Every child with this name.
    pub(crate) fn all<'a>(&'a self, ns: &'a str, name: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.children.iter().filter(move |c| c.is(ns, name))
    }

    pub(crate) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
}

/// One `<D:response>`: its href, its own status (for an href without props) and the props
/// that came with a 2xx status, by namespace and local name.
#[derive(Debug, Default)]
pub(crate) struct Response {
    pub href: String,
    pub status: Option<u16>,
    pub props: HashMap<(String, String), Element>,
}

impl Response {
    pub(crate) fn prop(&self, ns: &str, name: &str) -> Option<&Element> {
        self.props.get(&(ns.to_string(), name.to_string()))
    }
}

fn unreadable(reason: &str) -> Error {
    Error(format!("The calendar server sent a reply this app cannot read ({reason})."))
}

/// The responses of a 207 Multi-Status body.
pub(crate) fn multistatus(body: &[u8]) -> Result<Vec<Response>> {
    let root = document(body)?;
    if !root.is(DAV, "multistatus") {
        return Err(unreadable("not a multistatus"));
    }
    Ok(root.all(DAV, "response").map(response).collect())
}

fn response(element: &Element) -> Response {
    let mut response = Response {
        href: element.child(DAV, "href").map(|h| h.text.trim().to_string()).unwrap_or_default(),
        status: element.child(DAV, "status").and_then(|s| status_code(&s.text)),
        props: HashMap::new(),
    };
    for propstat in element.all(DAV, "propstat") {
        let code = propstat.child(DAV, "status").and_then(|s| status_code(&s.text));
        if !code.is_some_and(|c| (200..300).contains(&c)) {
            continue;
        }
        for prop in propstat.all(DAV, "prop").flat_map(|p| p.children.iter()) {
            response.props.insert((prop.ns.clone(), prop.name.clone()), prop.clone());
        }
    }
    response
}

/// The code of `HTTP/1.1 200 OK`.
fn status_code(line: &str) -> Option<u16> {
    line.split_whitespace().nth(1)?.parse().ok()
}

/// The whole document as a tree of elements, within the limits.
fn document(body: &[u8]) -> Result<Element> {
    if body.len() > MAX_BYTES {
        return Err(unreadable("too large"));
    }
    let text = std::str::from_utf8(body).map_err(|_| unreadable("not UTF-8"))?;
    let mut reader = NsReader::from_str(text);
    let mut open: Vec<Element> = Vec::new();
    let (mut elements, mut responses) = (0usize, 0usize);
    loop {
        let (ns, event) = reader.read_resolved_event().map_err(|_| unreadable("not well-formed"))?;
        let ns = match ns {
            ResolveResult::Bound(ns) => ns.0.to_string(),
            ResolveResult::Unbound => String::new(),
            ResolveResult::Unknown(_) => return Err(unreadable("an undeclared prefix")),
        };
        match event {
            Event::Start(start) => {
                not_too_deep(&open)?;
                open.push(element(ns, &start, &mut elements, &mut responses)?);
            }
            Event::Empty(start) => {
                not_too_deep(&open)?;
                let child = element(ns, &start, &mut elements, &mut responses)?;
                match open.last_mut() {
                    Some(parent) => parent.children.push(child),
                    None => return Ok(child),
                }
            }
            Event::End(_) => {
                let done = open.pop().ok_or_else(|| unreadable("not well-formed"))?;
                match open.last_mut() {
                    Some(parent) => parent.children.push(done),
                    None => return Ok(done),
                }
            }
            Event::Text(text) => push_text(&mut open, &text.xml10_content()),
            Event::CData(data) => push_text(&mut open, &data.xml10_content()),
            Event::GeneralRef(reference) => push_text(&mut open, &entity(&reference)?.to_string()),
            Event::DocType(_) => return Err(unreadable("a document type declaration")),
            Event::Eof => return Err(unreadable("not well-formed")),
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) => {}
        }
    }
}

fn not_too_deep(open: &[Element]) -> Result<()> {
    if open.len() >= MAX_DEPTH {
        return Err(unreadable("nested too deeply"));
    }
    Ok(())
}

fn element(ns: String, start: &BytesStart, elements: &mut usize, responses: &mut usize) -> Result<Element> {
    *elements += 1;
    if *elements > MAX_ELEMENTS {
        return Err(unreadable("too many elements"));
    }
    let name = start.local_name().as_ref().to_string();
    if ns == DAV && name == "response" {
        *responses += 1;
        if *responses > MAX_RESPONSES {
            return Err(unreadable("too many responses"));
        }
    }
    let mut attrs = Vec::new();
    for attr in start.attributes() {
        let attr = attr.map_err(|_| unreadable("not well-formed"))?;
        let key = attr.key.as_ref();
        if key == "xmlns" || key.starts_with("xmlns:") {
            continue;
        }
        // Only XML's own entities and numeric ones; anything else is an error.
        let value = attr.normalized_value(XmlVersion::Implicit1_0).map_err(|_| unreadable("an unknown entity"))?;
        attrs.push((attr.key.local_name().as_ref().to_string(), value.into_owned()));
    }
    Ok(Element { ns, name, attrs, ..Default::default() })
}

fn push_text(open: &mut [Element], text: &str) {
    if let Some(current) = open.last_mut() {
        current.text.push_str(text);
    }
}

/// `&lt;` and the other four of XML's own, or a numeric reference. Nothing is looked up
/// anywhere else: there is no document type to define more.
fn entity(reference: &quick_xml::events::BytesRef) -> Result<char> {
    if let Ok(Some(c)) = reference.resolve_char_ref() {
        return Ok(c);
    }
    match reference.as_ref() {
        "lt" => Ok('<'),
        "gt" => Ok('>'),
        "amp" => Ok('&'),
        "apos" => Ok('\''),
        "quot" => Ok('"'),
        _ => Err(unreadable("an unknown entity")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = include_str!("../../tests/fixtures/calendar/caldav/calendars.xml");

    #[test]
    fn multistatus_reads_props_by_namespace() {
        let responses = multistatus(HOME.as_bytes()).unwrap();
        assert_eq!(responses.len(), 5);
        let work = responses.iter().find(|r| r.href == "/dav/calendars/sam/work/").unwrap();
        assert_eq!(work.prop(DAV, "displayname").unwrap().text, "Work & Projects");
        assert_eq!(work.prop(APPLE, "calendar-color").unwrap().text, "#2563D9FF");
        assert_eq!(work.prop(CALENDARSERVER, "getctag").unwrap().text, "ctag-work-1");
        // The same local name in another namespace is another prop.
        assert!(work.prop(CALDAV, "displayname").is_none());
        let types = work.prop(DAV, "resourcetype").unwrap();
        assert!(types.child(DAV, "collection").is_some());
        assert!(types.child(CALDAV, "calendar").is_some());
        let comps: Vec<&str> = work
            .prop(CALDAV, "supported-calendar-component-set")
            .unwrap()
            .all(CALDAV, "comp")
            .filter_map(|c| c.attr("name"))
            .collect();
        assert_eq!(comps, ["VEVENT", "VTODO"]);
        // A prop the server answered 404 for is left out.
        assert!(work.prop(DAV, "sync-token").is_none());
        // An href without props keeps its own status.
        let gone = responses.iter().find(|r| r.href == "/dav/calendars/sam/gone/").unwrap();
        assert_eq!(gone.status, Some(404));
        assert!(gone.props.is_empty());
        // Character references and XML's own entities are read.
        let holidays = responses.iter().find(|r| r.href == "/dav/calendars/sam/holidays/").unwrap();
        assert_eq!(holidays.prop(DAV, "displayname").unwrap().text, "Holidays <Lantern> \u{e9}");
    }

    #[test]
    fn a_doctype_is_refused() {
        let body = r#"<?xml version="1.0"?>
<!DOCTYPE multistatus [<!ENTITY x SYSTEM "file:///etc/hostname">]>
<D:multistatus xmlns:D="DAV:"><D:response><D:href>&x;</D:href></D:response></D:multistatus>"#;
        let error = multistatus(body.as_bytes()).unwrap_err();
        assert!(error.0.contains("document type"), "{}", error.0);
        // Even one that declares nothing.
        let empty = "<!DOCTYPE multistatus><D:multistatus xmlns:D=\"DAV:\"/>";
        assert!(multistatus(empty.as_bytes()).unwrap_err().0.contains("document type"));
    }

    #[test]
    fn oversized_deep_or_crowded_documents_are_refused() {
        let open = "<D:multistatus xmlns:D=\"DAV:\">";
        let close = "</D:multistatus>";
        // Too large, before any parsing: not even well-formed.
        let big = vec![b' '; MAX_BYTES + 1];
        assert!(multistatus(&big).unwrap_err().0.contains("too large"));
        // 32 levels are read; 33 are not.
        let nest = |levels: usize| format!("{open}{}{}{close}", "<D:x>".repeat(levels - 1), "</D:x>".repeat(levels - 1));
        assert!(multistatus(nest(32).as_bytes()).is_ok());
        assert!(multistatus(nest(33).as_bytes()).unwrap_err().0.contains("nested too deeply"));
        // Self-closing elements count as a level too.
        let empty_deep = format!("{open}{}<D:x/>{}{close}", "<D:x>".repeat(31), "</D:x>".repeat(31));
        assert!(multistatus(empty_deep.as_bytes()).unwrap_err().0.contains("nested too deeply"));
        // 10 000 responses are read; 10 001 are not.
        let crowd = |n: usize| format!("{open}{}{close}", "<D:response><D:href>/a</D:href></D:response>".repeat(n));
        assert_eq!(multistatus(crowd(10_000).as_bytes()).unwrap().len(), 10_000);
        assert!(multistatus(crowd(10_001).as_bytes()).unwrap_err().0.contains("too many responses"));
        // Many tiny elements of any name are capped as well.
        let tiny = format!("{open}{}{close}", "<D:x/>".repeat(MAX_ELEMENTS));
        assert!(multistatus(tiny.as_bytes()).unwrap_err().0.contains("too many elements"));
    }

    #[test]
    fn entities_beyond_xml_s_own_are_refused() {
        let wrap = |inner: &str| format!("<D:multistatus xmlns:D=\"DAV:\"><D:response><D:href>{inner}</D:href></D:response></D:multistatus>");
        let read = multistatus(wrap("/a&amp;b&lt;&gt;&apos;&quot;&#65;&#x42;").as_bytes()).unwrap();
        assert_eq!(read[0].href, "/a&b<>'\"AB");
        for unknown in ["&nbsp;", "&x;", "&lol9;"] {
            let error = multistatus(wrap(unknown).as_bytes()).unwrap_err();
            assert!(error.0.contains("unknown entity"), "{unknown}: {}", error.0);
        }
        // In an attribute as well.
        let attr = "<D:multistatus xmlns:D=\"DAV:\"><D:response><D:href a=\"&x;\">/a</D:href></D:response></D:multistatus>";
        assert!(multistatus(attr.as_bytes()).unwrap_err().0.contains("unknown entity"));
        // The error never repeats the reply.
        assert!(!multistatus(wrap("&secret;").as_bytes()).unwrap_err().0.contains("secret"));
    }
}
