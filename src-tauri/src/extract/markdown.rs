//! Writes the simple Markdown that Word and HTML files become.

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
