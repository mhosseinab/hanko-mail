//! HTML files, read tag by tag with the tokenizer of html5ever. No tree is built, so depth does not
//! matter, and nothing is run or fetched.

use super::markdown::Markdown;
use super::out::Out;
use super::{text, Status};
use encoding_rs::Encoding;
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{BufferQueue, Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts};
use std::cell::{Cell, RefCell};

/// The text is handed over in pieces, to look at the limits in between.
const PIECE: usize = 64 * 1024;

pub fn read(bytes: &[u8], out: &mut Out) -> Result<(), Status> {
    let page = text::decode(bytes, declared_encoding(bytes));
    let tokenizer = Tokenizer::new(Page::default(), TokenizerOpts::default());
    let input = BufferQueue::default();
    let mut rest = page.as_ref();
    while !rest.is_empty() && !out.stop(tokenizer.sink.markdown.borrow().len()) {
        let mut end = rest.len().min(PIECE);
        while !rest.is_char_boundary(end) {
            end -= 1;
        }
        input.push_back(StrTendril::from(&rest[..end]));
        let _ = tokenizer.feed(&input);
        rest = &rest[end..];
    }
    tokenizer.end();
    out.add(None, &tokenizer.sink.markdown.take().finish());
    Ok(())
}

/// The page itself, without all that a mail may not have either.
pub fn clean(bytes: &[u8], out: &mut Out) -> Result<(), Status> {
    if text::is_binary(bytes) {
        return Err(Status::Broken);
    }
    out.add(None, &crate::parse::sanitize_html(&text::decode(bytes, declared_encoding(bytes))));
    Ok(())
}

/// From `<meta charset="...">` or `content="text/html; charset=..."`.
fn declared_encoding(bytes: &[u8]) -> Option<&'static Encoding> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_ascii_lowercase();
    let (_, rest) = head.split_once("charset=")?;
    let rest = rest.trim_start_matches(['"', '\'', ' ']);
    let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && !"-_:.".contains(c)).unwrap_or(rest.len());
    Encoding::for_label(&rest.as_bytes()[..end])
}

#[derive(Default)]
struct Page {
    markdown: RefCell<Markdown>,
    /// The element whose text is left out, as a script.
    skipped: RefCell<Option<String>>,
    lists: Cell<usize>,
    preformatted: Cell<bool>,
}

impl TokenSink for Page {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        match token {
            Token::CharacterTokens(text) if self.skipped.borrow().is_none() => {
                if self.preformatted.get() {
                    self.markdown.borrow_mut().push(&text);
                } else {
                    self.markdown.borrow_mut().push_flowing(&text);
                }
            }
            Token::TagToken(tag) if tag.kind == TagKind::StartTag => return self.start(&tag),
            Token::TagToken(tag) => self.end(&tag.name),
            _ => {}
        }
        TokenSinkResult::Continue
    }
}

impl Page {
    fn start(&self, tag: &Tag) -> TokenSinkResult<()> {
        let raw = match &*tag.name {
            "script" => Some(RawKind::ScriptData),
            "style" | "xmp" | "iframe" | "noembed" | "noframes" => Some(RawKind::Rawtext),
            "title" | "textarea" => Some(RawKind::Rcdata),
            _ => None,
        };
        if let Some(raw) = raw {
            *self.skipped.borrow_mut() = Some(tag.name.to_string());
            return TokenSinkResult::RawData(raw);
        }
        let mut markdown = self.markdown.borrow_mut();
        match &*tag.name {
            "br" => markdown.line_break(),
            "img" => markdown.push("[picture]"),
            "table" => markdown.start_table(),
            "ul" | "ol" => {
                markdown.end_block();
                self.lists.set(self.lists.get() + 1);
            }
            "li" => {
                markdown.end_block();
                markdown.item(self.lists.get().saturating_sub(1));
            }
            "pre" => {
                markdown.end_block();
                self.preformatted.set(true);
            }
            name => {
                if let Some(level) = heading(name) {
                    markdown.end_block();
                    markdown.heading(level);
                } else if is_block(name) {
                    markdown.start_block();
                }
            }
        }
        TokenSinkResult::Continue
    }

    fn end(&self, name: &str) {
        let skipped = self.skipped.borrow().clone();
        if let Some(skipped) = skipped {
            if skipped == name {
                *self.skipped.borrow_mut() = None;
            }
            return;
        }
        let mut markdown = self.markdown.borrow_mut();
        match name {
            "td" | "th" => markdown.end_cell(),
            "tr" => markdown.end_row(),
            "table" => markdown.end_table(),
            "ul" | "ol" => {
                markdown.end_block();
                self.lists.set(self.lists.get().saturating_sub(1));
            }
            "pre" => {
                markdown.end_block();
                self.preformatted.set(false);
            }
            "li" => markdown.end_block(),
            _ if heading(name).is_some() || is_block(name) => markdown.end_block(),
            _ => {}
        }
    }
}

fn heading(name: &str) -> Option<usize> {
    match name.as_bytes() {
        [b'h', level @ b'1'..=b'6'] => Some(usize::from(level - b'0')),
        _ => None,
    }
}

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "nav" | "aside" | "address"
            | "blockquote" | "figure" | "figcaption" | "form" | "fieldset" | "hr" | "dl" | "dt" | "dd" | "caption"
            | "center" | "body" | "option"
    )
}
