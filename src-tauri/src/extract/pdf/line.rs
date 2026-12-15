//! Makes lines and words of the text pieces of a page.

use super::glyphs::Unit;
use unicode_bidi::BidiClass::{self, AL, AN, EN, ES, ET, L, NSM, R};
use unicode_bidi::{bidi_class, BidiInfo, Level};
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// The gaps between two glyphs, as parts of the font size, from which on there is a space, and from
/// which on the next column of a table.
const SPACE: f32 = 0.17;
const COLUMN: f32 = 1.5;
/// The distance between two lines from which on there is an empty one between them.
const PARAGRAPH: f32 = 1.9;

pub fn text(units: Vec<Unit>) -> String {
    let mut text = String::new();
    let mut last: Option<Unit> = None;
    let mut units = units.into_iter().peekable();
    while let Some(first) = units.next() {
        let mut line = vec![first];
        while let Some(next) = units.next_if(|unit| unit.same_line(&line[0])) {
            line.push(next);
        }
        let mut place = line[0].clone();
        place.size = line.iter().map(|unit| unit.size).fold(0.0, f32::max);
        let line = words(line);
        if line.trim().is_empty() {
            continue;
        }
        if let Some(last) = &last {
            let down = last.across - place.across;
            let up = 0.4 * last.size.max(place.size);
            // A heading stands farther from its text than the lines of the text, not than its own.
            let near = !last.same_direction(&place) || (-up..PARAGRAPH * last.size.min(place.size)).contains(&down);
            text.push_str(if near { "\n" } else { "\n\n" });
        }
        text.push_str(line.trim());
        last = Some(place);
    }
    text
}

/// The text of one line in reading order.
fn words(mut units: Vec<Unit>) -> String {
    for unit in &mut units {
        unit.text = plain(&unit.text);
    }
    units.retain(|unit| !unit.text.is_empty());
    join_parts(&mut units);
    units.sort_by(|a, b| a.along.total_cmp(&b.along));
    // A heading may be drawn twice, a hair apart, to look bold.
    units.dedup_by(|next, unit| next.text == unit.text && next.along - unit.along < 0.1 * unit.size && !is_space(unit));
    join_marks(&mut units);
    let pieces = with_spaces(units);
    reading_order(pieces)
}

fn is_space(unit: &Unit) -> bool {
    unit.text.chars().all(char::is_whitespace)
}

/// Letters in the shapes that fonts keep for them become the letters themselves.
fn plain(text: &str) -> String {
    let mut plain = String::new();
    for c in text.chars() {
        match c {
            '\u{FB00}'..='\u{FB4F}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}' => {
                // Some stand for a mark on a space; the mark belongs to the letter before.
                plain.extend(std::iter::once(c).nfkc().filter(|c| *c != ' '));
            }
            '\u{F0B7}' => plain.push('•'),
            '\u{A0}' | '\t' | '\n' | '\r' => plain.push(' '),
            // Places in a font without a meaning outside it, and marks that only steer the order.
            '\u{E000}'..='\u{F8FF}' | '\u{FFFD}' | '\u{FEFF}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}' => {}
            c if c.is_control() => {}
            c => plain.push(c),
        }
    }
    plain
}

/// Adds the later part of a joined letter, as the alef of a lam-alef, to the first: some files give
/// it as a glyph without a width at the same place.
fn join_parts(units: &mut Vec<Unit>) {
    units.dedup_by(|part, unit| {
        let joined = part.width == 0.0
            && (part.along - unit.along).abs() < 0.01 * unit.size
            && [&part.text, &unit.text].iter().all(|text| text.chars().all(char::is_alphabetic));
        if joined {
            unit.text.push_str(&part.text);
        }
        joined
    });
}

/// Adds an accent or vowel mark that is drawn by itself to the letter it stands at.
fn join_marks(units: &mut Vec<Unit>) {
    let is_mark = |unit: &Unit| unit.text.chars().all(is_combining_mark);
    for at in 0..units.len() {
        if !is_mark(&units[at]) {
            continue;
        }
        let middle = units[at].along + units[at].width / 2.0;
        let off = |unit: &Unit| (unit.along + unit.width / 2.0 - middle).abs();
        let near = at.saturating_sub(3)..(at + 4).min(units.len());
        let letter = near
            .filter(|other| !is_space(&units[*other]) && !is_mark(&units[*other]))
            .min_by(|a, b| off(&units[*a]).total_cmp(&off(&units[*b])));
        if let Some(letter) = letter {
            let mark = std::mem::take(&mut units[at].text);
            units[letter].text.push_str(&mark);
        }
    }
    units.retain(|unit| !unit.text.is_empty());
}

struct Piece {
    text: String,
    given: bool,
}

/// The pieces from left to right, with a space or a tab between two words.
fn with_spaces(units: Vec<Unit>) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut end = 0.0f32;
    let mut space = false;
    for unit in units {
        if is_space(&unit) {
            space = true;
            continue;
        }
        let gap = (unit.along - end) / unit.size.max(f32::MIN_POSITIVE);
        if !pieces.is_empty() && (space || gap > SPACE) {
            let text = if gap > COLUMN { "\t" } else { " " };
            pieces.push(Piece { text: text.to_string(), given: false });
        }
        end = if pieces.is_empty() { unit.along + unit.width } else { end.max(unit.along + unit.width) };
        space = false;
        pieces.push(Piece { text: unit.text, given: unit.given });
    }
    pieces
}

/// Glyphs stand from left to right on the page. This undoes what was done to Arabic, Persian or
/// Hebrew text to get it there.
fn reading_order(pieces: Vec<Piece>) -> String {
    let classes: Vec<BidiClass> = pieces.iter().map(class).collect();
    if !classes.contains(&R) {
        return pieces.into_iter().map(|piece| piece.text).collect();
    }
    let levels = levels(&classes, &pieces);
    let order = BidiInfo::reorder_visual(&levels);
    let (mut turned, mut kept) = (String::new(), String::new());
    for at in order {
        let text = &pieces[at].text;
        match mirrored(text) {
            Some(other) if levels[at].is_rtl() && !pieces[at].given => turned.push(other),
            _ => turned.push_str(text),
        }
        kept.push_str(text);
    }
    // Most files give the shape of a bracket, but some its meaning.
    if single_brackets(&kept) < single_brackets(&turned) { kept } else { turned }
}

/// How many brackets have no other one that opens or closes them.
fn single_brackets(text: &str) -> usize {
    let mut open = Vec::new();
    let mut single = 0;
    for c in text.chars() {
        match c {
            '(' => open.push(')'),
            '[' => open.push(']'),
            '{' => open.push('}'),
            '«' => open.push('»'),
            ')' | ']' | '}' | '»' if open.last() == Some(&c) => {
                open.pop();
            }
            ')' | ']' | '}' | '»' => single += 1,
            _ => {}
        }
    }
    single + open.len()
}

/// R, L or EN (any number) by the first letter or digit, otherwise what its sign is.
fn class(piece: &Piece) -> BidiClass {
    let mut classes = piece.text.chars().map(bidi_class);
    let class = classes.clone().find(|class| matches!(class, R | AL | L | EN | AN)).or(classes.next());
    match class {
        Some(R | AL) => R,
        Some(EN | AN) => EN,
        Some(class) => class,
        None => NSM,
    }
}

/// Which pieces stand against the direction of the line: 1 for right to left, 2 for what is written
/// from left to right inside that.
fn levels(classes: &[BidiClass], pieces: &[Piece]) -> Vec<Level> {
    // Words count, not letters, as one web address in an Arabic line has many.
    let is_gap = |piece: &Piece| piece.text == " " || piece.text == "\t";
    let (mut to_left, mut to_right, mut at) = (0, 0, 0);
    for word in pieces.split(is_gap) {
        match classes[at..at + word.len()].iter().find(|class| matches!(class, R | L)) {
            Some(&R) => to_left += 1,
            Some(_) => to_right += 1,
            None => {}
        }
        at += word.len() + 1;
    }
    let rtl_line = to_left >= to_right;
    let mut levels = vec![u8::from(rtl_line); classes.len()];
    if !rtl_line {
        mark_runs(&mut levels, 1, |at| classes[at] == R, |at| classes[at] != L);
    }
    // Words and the numbers after them, as in "Type 5 GmbH", stay together across a space.
    let inside = |at: usize, levels: &[u8]| levels[at] > 0;
    let mut at = 0;
    while at < classes.len() {
        let start = at;
        at += 1;
        if !inside(start, &levels) || !matches!(classes[start], L | EN) {
            continue;
        }
        let mut end = start;
        let word = classes[start] == L;
        let arabic = follows_arabic(&classes[start..], &pieces[start..]);
        for next in start + 1..classes.len() {
            match classes[next] {
                L if word || next == end + 1 => end = next,
                EN if word || next == end + 1 || joins_number(&classes[end + 1..next], &pieces[end + 1..next], arabic) => end = next,
                R | L | EN => break,
                _ if pieces[next].text == "\t" => break,
                _ => {}
            }
        }
        levels[start..=end].fill(2);
        at = end + 1;
    }
    levels.into_iter().map(|level| Level::new(level).expect("at most 2")).collect()
}

/// Whether the letter before a number, which stands to its right, is an Arabic or Persian one.
fn follows_arabic(classes: &[BidiClass], pieces: &[Piece]) -> bool {
    let letter = classes.iter().position(|class| matches!(class, R | L));
    letter.is_some_and(|at| pieces[at].text.chars().any(|c| bidi_class(c) == AL))
}

/// Whether what stands between two numbers is the one sign of a decimal, a date or a time. After
/// Arabic letters the parts of a number with a hyphen stand from right to left.
fn joins_number(classes: &[BidiClass], pieces: &[Piece], arabic: bool) -> bool {
    matches!(classes, [BidiClass::CS])
        || (!arabic && matches!(classes, [ES | ET])) || matches!(pieces, [piece] if piece.text == "/" || piece.text == "٫")
}

/// Sets the level of every run that starts and ends with a wanted piece and has only allowed ones.
fn mark_runs(levels: &mut [u8], level: u8, wanted: impl Fn(usize) -> bool, allowed: impl Fn(usize) -> bool) {
    let mut start = None;
    let mut end = 0;
    for at in 0..levels.len() {
        if wanted(at) {
            start = start.or(Some(at));
            end = at;
        } else if !allowed(at) {
            if let Some(start) = start.take() {
                levels[start..=end].fill(level);
            }
        }
    }
    if let Some(start) = start {
        levels[start..=end].fill(level);
    }
}

fn mirrored(text: &str) -> Option<char> {
    Some(match text {
        "(" => ')',
        ")" => '(',
        "[" => ']',
        "]" => '[',
        "{" => '}',
        "}" => '{',
        "<" => '>',
        ">" => '<',
        "«" => '»',
        "»" => '«',
        _ => return None,
    })
}
