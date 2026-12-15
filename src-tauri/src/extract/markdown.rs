//! Writes the simple Markdown that Word and HTML files become, and turns it into HTML for the viewer.

/// One row of a table, or nothing if all its cells are empty.
pub fn row<S: AsRef<str>>(cells: &[S]) -> String {
    let cells: Vec<String> = cells.iter().map(|cell| one_line(cell.as_ref()).replace('|', "\\|")).collect();
    if cells.iter().all(String::is_empty) {
        return String::new();
    }
    format!("| {} |", cells.join(" | "))
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Clone, Copy, PartialEq)]
enum Block {
    Text,
    Item,
    Row,
}

#[derive(Default)]
pub struct Markdown {
    done: String,
    /// The paragraph or cell being written.
    line: String,
    /// What goes before the paragraph: "# " or "- ".
    mark: String,
    last: Option<Block>,
    /// The cells of the current row of each open table. A table with another one inside is there
    /// for the layout: it has none, and what it holds is written as plain paragraphs.
    tables: Vec<Option<Vec<String>>>,
}

impl Markdown {
    pub fn len(&self) -> usize {
        self.done.len() + self.line.len()
    }

    pub fn push(&mut self, text: &str) {
        self.line.push_str(text);
    }

    /// Adds text in which all white space counts as one space.
    pub fn push_flowing(&mut self, text: &str) {
        for c in text.chars() {
            if !c.is_whitespace() {
                self.line.push(c);
            } else if !self.line.is_empty() && !self.line.ends_with([' ', '\n']) {
                self.line.push(' ');
            }
        }
    }

    pub fn line_break(&mut self) {
        self.line.truncate(self.line.trim_end_matches(' ').len());
        self.line.push('\n');
    }

    pub fn heading(&mut self, level: usize) {
        self.mark = "#".repeat(level.clamp(1, 6)) + " ";
    }

    pub fn item(&mut self, depth: usize) {
        self.mark = "  ".repeat(depth.min(8)) + "- ";
    }

    pub fn no_item(&mut self) {
        if !self.is_heading() {
            self.mark.clear();
        }
    }

    pub fn is_heading(&self) -> bool {
        self.mark.starts_with('#')
    }

    /// Ends a paragraph, a heading or a list item. In a cell it only keeps the words apart.
    pub fn end_block(&mut self) {
        let mark = std::mem::take(&mut self.mark);
        if let Some(Some(_)) = self.tables.last() {
            self.line.push(' ');
            return;
        }
        let line = std::mem::take(&mut self.line);
        let line = line.trim_end().trim_start_matches('\n');
        if !line.trim().is_empty() {
            let kind = if mark.ends_with("- ") { Block::Item } else { Block::Text };
            self.write(kind, &(mark + line));
        }
    }

    /// Ends what came before a new paragraph. A mark waiting for its text, as in `<li><p>`, stays.
    pub fn start_block(&mut self) {
        if !self.line.trim().is_empty() {
            self.end_block();
        }
    }

    pub fn start_table(&mut self) {
        if let Some(Some(cells)) = self.tables.last_mut() {
            let cells = std::mem::take(cells);
            *self.tables.last_mut().expect("just seen") = None;
            let line = std::mem::take(&mut self.line);
            for cell in cells {
                self.line = cell;
                self.end_block();
            }
            self.line = line;
        }
        self.end_block();
        self.tables.push(Some(Vec::new()));
    }

    pub fn end_cell(&mut self) {
        match self.tables.last_mut() {
            Some(Some(cells)) => cells.push(std::mem::take(&mut self.line)),
            _ => self.end_block(),
        }
    }

    pub fn end_row(&mut self) {
        if let Some(Some(cells)) = self.tables.last_mut() {
            let row = row(&std::mem::take(cells));
            if !row.is_empty() {
                self.write(Block::Row, &row);
            }
        }
    }

    pub fn end_table(&mut self) {
        self.tables.pop();
        self.end_block();
        if self.last == Some(Block::Row) {
            self.last = Some(Block::Text);
        }
    }

    pub fn finish(mut self) -> String {
        while !self.tables.is_empty() {
            self.end_cell();
            self.end_row();
            self.end_table();
        }
        self.end_block();
        self.done
    }

    fn write(&mut self, kind: Block, text: &str) {
        if let Some(last) = self.last {
            self.done.push_str(if last == kind && kind != Block::Text { "\n" } else { "\n\n" });
        }
        self.done.push_str(text);
        self.last = Some(kind);
    }
}

/// The lines in one piece of HTML. The viewer adds pieces as the reader gets to them.
const PIECE: usize = 250;

const PARAGRAPH: &str = "</p>";
const LIST: &str = "</li></ul>";
const TABLE: &str = "</table>";

/// The text of a file as simple HTML, in pieces that each stand on their own. All that the file says
/// is escaped: the only tags are the ones written here.
pub fn to_html(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    lines.chunks(PIECE).map(piece).filter(|html| !html.is_empty()).collect()
}

fn piece(lines: &[&str]) -> String {
    let mut html = String::new();
    // The ends of what is open, the innermost last: one paragraph, one table, or lists in each other.
    let mut open: Vec<&str> = Vec::new();
    for line in lines {
        let start = line.trim_start_matches(' ');
        let level = start.len() - start.trim_start_matches('#').len();
        if let Some(item) = start.strip_prefix("- ") {
            if open.last() != Some(&LIST) {
                close(&mut html, &mut open, 0);
            }
            let depth = ((line.len() - start.len()) / 2).min(open.len());
            close(&mut html, &mut open, depth + 1);
            if open.len() > depth {
                html.push_str("</li><li>");
            } else {
                html.push_str("<ul><li>");
                open.push(LIST);
            }
            html.push_str(&escape(item));
        } else if let Some(cells) = line.strip_prefix("| ").and_then(|row| row.strip_suffix(" |")) {
            if open.last() != Some(&TABLE) {
                close(&mut html, &mut open, 0);
                html.push_str("<table>");
                open.push(TABLE);
            }
            let cells = cells.split(" | ").map(|cell| format!("<td>{}</td>", escape(&cell.replace("\\|", "|"))));
            html.push_str(&format!("<tr>{}</tr>", cells.collect::<String>()));
        } else if (1..=6).contains(&level) && start[level..].starts_with(' ') {
            close(&mut html, &mut open, 0);
            let tag = level.min(4);
            html.push_str(&format!("<h{tag}>{}</h{tag}>", escape(&start[level + 1..])));
        } else if start.is_empty() {
            close(&mut html, &mut open, 0);
        } else if matches!(open.last(), Some(&(PARAGRAPH | LIST))) {
            html.push_str(&format!("<br>{}", escape(line)));
        } else {
            close(&mut html, &mut open, 0);
            html.push_str(&format!("<p>{}", escape(line)));
            open.push(PARAGRAPH);
        }
    }
    close(&mut html, &mut open, 0);
    html
}

/// Ends what is open until only `left` of it is.
fn close(html: &mut String, open: &mut Vec<&str>, left: usize) {
    while open.len() > left {
        html.push_str(open.pop().unwrap_or_default());
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::{row, to_html, Markdown, PIECE};

    #[test]
    fn what_a_file_says_becomes_simple_html_and_none_of_it_is_taken_as_html() {
        let mut markdown = Markdown::default();
        markdown.heading(5);
        markdown.push("Offer <script>");
        markdown.end_block();
        markdown.push("one & two\nthree");
        markdown.end_block();
        for (depth, text) in [(0, "a"), (2, "b"), (0, "c")] {
            markdown.item(depth);
            markdown.push(text);
            markdown.end_block();
        }
        assert_eq!(
            to_html(&markdown.finish()),
            ["<h4>Offer &lt;script&gt;</h4><p>one &amp; two<br>three</p><ul><li>a<ul><li>b</li></ul></li><li>c</li></ul>"]
        );
    }

    #[test]
    fn a_row_gives_back_the_cells_it_was_made_of() {
        let text = format!("## Sheet\n{}\n{}\n\nafter", row(&["a|b", "", "", "d"]), row(&["<i>", "\\"]));
        assert_eq!(
            to_html(&text),
            ["<h2>Sheet</h2><table><tr><td>a|b</td><td></td><td></td><td>d</td></tr><tr><td>&lt;i&gt;</td><td>\\</td></tr></table><p>after</p>"]
        );
    }

    #[test]
    fn a_long_file_comes_in_pieces_that_stand_on_their_own() {
        let pieces = to_html(&vec!["| a |"; PIECE + 1].join("\n"));
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces[1], "<table><tr><td>a</td></tr></table>");
        assert!(to_html("\n\n").is_empty());
    }
}
