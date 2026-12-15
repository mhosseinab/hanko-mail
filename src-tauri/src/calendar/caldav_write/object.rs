//! A calendar object as the server holds it, changed line by line: a line the change does not
//! touch keeps the server's own text, folds included; only the lines written are folded anew.

use crate::ical::fold;

/// One content line: as the server wrote it (folded, lines joined by CRLF) and unfolded.
#[derive(Debug, Clone)]
pub(super) struct Line {
    raw: String,
    pub(super) text: String,
}

impl Line {
    pub(super) fn new(text: String) -> Line {
        Line { raw: fold(&text), text }
    }

    /// The name and each parameter as written, and the value: split at `;` and the first `:`
    /// outside quotes. A quote left open does not hide the value: the line is then split as if
    /// it had no quotes, as the reader splits it (`ical::split_line`).
    pub(super) fn head(&self) -> (Vec<&str>, &str) {
        match (self.split(true), self.split(false)) {
            ((parts, Some(value)), _) | (_, (parts, Some(value))) => (parts, value),
            ((parts, None), _) => (parts, ""),
        }
    }

    fn split(&self, quotes: bool) -> (Vec<&str>, Option<&str>) {
        let (mut parts, mut quoted, mut from) = (Vec::new(), false, 0);
        for (i, c) in self.text.char_indices() {
            match c {
                '"' => quoted = quotes && !quoted,
                ';' if !quoted => {
                    parts.push(&self.text[from..i]);
                    from = i + 1;
                }
                ':' if !quoted => {
                    parts.push(&self.text[from..i]);
                    return (parts, Some(&self.text[i + 1..]));
                }
                _ => {}
            }
        }
        parts.push(&self.text[from..]);
        (parts, None)
    }

    /// The property's name, upper case.
    pub(super) fn name(&self) -> String {
        self.head().0[0].trim().to_ascii_uppercase()
    }

    pub(super) fn value(&self) -> &str {
        self.head().1
    }

    /// A parameter's value, without quotes.
    pub(super) fn param(&self, name: &str) -> Option<String> {
        let (parts, _) = self.head();
        parts[1..].iter().filter_map(|p| p.split_once('=')).find(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().trim_matches('"').to_string())
    }

    /// `BEGIN:<component>` or `END:<component>`, as (BEGIN or END, the component).
    fn edge(&self) -> Option<(bool, String)> {
        let name = self.name();
        let value = self.value().trim().to_ascii_uppercase();
        match name.as_str() {
            "BEGIN" => Some((true, value)),
            "END" => Some((false, value)),
            _ => None,
        }
    }
}

/// Lines with folding undone (RFC 5545 §3.1), each keeping its folded text. CRLF or bare LF.
pub(super) fn read(text: &str) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        match (raw.strip_prefix([' ', '\t']), lines.last_mut()) {
            (Some(rest), Some(last)) => {
                last.raw.push_str("\r\n");
                last.raw.push_str(raw);
                last.text.push_str(rest);
            }
            _ if raw.is_empty() => {}
            _ => lines.push(Line { raw: raw.to_string(), text: raw.to_string() }),
        }
    }
    lines
}

/// The lines as the body of a PUT: CRLF after each.
pub(super) fn text(lines: &[Line]) -> String {
    lines.iter().map(|l| format!("{}\r\n", l.raw)).collect()
}

/// The `component`s at any depth: the indexes of each one's BEGIN and END lines.
pub(super) fn spans(lines: &[Line], component: &str) -> Vec<(usize, usize)> {
    let (mut stack, mut found) = (Vec::<(String, usize)>::new(), Vec::new());
    for (i, line) in lines.iter().enumerate() {
        match line.edge() {
            Some((true, name)) => stack.push((name, i)),
            // An END that does not close the open component (a stray END:VALARM) is skipped,
            // as the reader skips it.
            Some((false, name)) if stack.last().is_some_and(|(open, _)| *open == name) => {
                if let Some((_, begin)) = stack.pop().filter(|(name, _)| name == component) {
                    found.push((begin, i));
                }
            }
            Some((false, _)) | None => {}
        }
    }
    found.sort();
    found
}

/// One component (a VEVENT or a VALARM), from its BEGIN line to its END line.
#[derive(Debug, Clone)]
pub(super) struct Component {
    pub(super) lines: Vec<Line>,
}

impl Component {
    pub(super) fn text(&self) -> String {
        text(&self.lines)
    }

    /// The indexes of the component's own properties, not those of its sub-components.
    /// A stray END, one that closes no open sub-component, is skipped as `spans` skips it.
    fn own(&self) -> Vec<usize> {
        let mut open = Vec::new();
        let mut own = Vec::new();
        for (i, line) in self.lines.iter().enumerate().take(self.lines.len().saturating_sub(1)).skip(1) {
            match line.edge() {
                Some((true, name)) => open.push(name),
                Some((false, name)) if open.last() == Some(&name) => {
                    open.pop();
                }
                Some((false, _)) => {}
                None if open.is_empty() => own.push(i),
                None => {}
            }
        }
        own
    }

    /// The component's own `name` lines.
    pub(super) fn all(&self, name: &str) -> Vec<&Line> {
        self.own().into_iter().map(|i| &self.lines[i]).filter(|l| l.name() == name).collect()
    }

    pub(super) fn get(&self, name: &str) -> Option<&Line> {
        self.all(name).into_iter().next()
    }

    /// Where a new property goes: before the first sub-component, or else the END line.
    fn end_of_properties(&self) -> usize {
        let child = self.lines.iter().enumerate().skip(1).find(|(_, l)| l.edge().is_some_and(|(begin, _)| begin));
        child.map_or(self.lines.len() - 1, |(i, _)| i)
    }

    /// Replaces the component's own `name` lines with `with`, where the first of them was, or
    /// else after its properties. A line whose text is unchanged keeps the server's own.
    pub(super) fn set(&mut self, name: &str, with: Vec<String>) {
        let at: Vec<usize> = self.own().into_iter().filter(|i| self.lines[*i].name() == name).collect();
        let mut old: Vec<Line> = at.iter().map(|i| self.lines[*i].clone()).collect();
        let new: Vec<Line> = with
            .into_iter()
            .map(|text| match old.iter().position(|l| l.text == text) {
                Some(i) => old.remove(i),
                None => Line::new(text),
            })
            .collect();
        let insert = at.first().copied().unwrap_or_else(|| self.end_of_properties());
        for i in at.iter().rev() {
            self.lines.remove(*i);
        }
        self.lines.splice(insert..insert, new);
    }

    /// Adds one property after the component's others.
    pub(super) fn add(&mut self, text: String) {
        let at = self.end_of_properties();
        self.lines.insert(at, Line::new(text));
    }

    /// The direct sub-components of kind `component` (such as VALARM).
    pub(super) fn children(&self, component: &str) -> Vec<Component> {
        spans(&self.lines[1..self.lines.len() - 1], component)
            .into_iter()
            .map(|(b, e)| Component { lines: self.lines[b + 1..=e + 1].to_vec() })
            .collect()
    }

    /// Keeps only the sub-components of kind `component` that `keep` accepts.
    pub(super) fn retain_children(&mut self, component: &str, keep: impl Fn(&Component) -> bool) {
        let spans = spans(&self.lines[1..self.lines.len() - 1], component);
        for (b, e) in spans.into_iter().rev() {
            let child = Component { lines: self.lines[b + 1..=e + 1].to_vec() };
            if !keep(&child) {
                self.lines.drain(b + 1..=e + 1);
            }
        }
    }

    /// Adds a sub-component before the END line.
    pub(super) fn add_child(&mut self, lines: Vec<String>) {
        let at = self.lines.len() - 1;
        self.lines.splice(at..at, lines.into_iter().map(Line::new));
    }
}
