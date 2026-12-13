//! Excel and OpenDocument sheets, one part for each. Cells hold their stored values: no formula is
//! calculated.

use super::kind::Format;
use super::markdown::row;
use super::out::Out;
use super::Status;
use calamine::{Data, DataType, ExcelDateTime, Ods, OdsError, Reader, Xls, XlsError, XlsOptions, Xlsx, XlsxError};
use std::io::Cursor;

/// An Excel 97 file is laid out in full in memory, with its empty cells.
const XLS_CELLS: usize = 5_000_000;
/// More empty cells than this in a row of a sheet are written as one.
const GAP: u32 = 20;

pub fn read(bytes: &[u8], format: Format, out: &mut Out) -> Result<(), Status> {
    let file = Cursor::new(bytes);
    match format {
        Format::Xlsx => read_xlsx(Xlsx::new(file).map_err(xlsx_status)?, out),
        Format::Xls => {
            let mut options = XlsOptions::default();
            options.max_cells = XLS_CELLS;
            let book = Xls::new_with_options(file, options).map_err(|error| match error {
                XlsError::Password => Status::Locked,
                XlsError::CellLimitExceeded { .. } => Status::TooLarge,
                _ => Status::Broken,
            })?;
            read_ranges(book, out)
        }
        Format::Ods => {
            let book = Ods::new(file).map_err(|error| match error {
                OdsError::Password => Status::Locked,
                OdsError::CellLimitExceeded { .. } => Status::TooLarge,
                _ => Status::Broken,
            })?;
            read_ranges(book, out)
        }
    }
}

fn xlsx_status(error: XlsxError) -> Status {
    match error {
        XlsxError::Password => Status::Locked,
        _ => Status::Broken,
    }
}

/// Reads cell by cell, so that two cells in far corners do not cost the area between them.
fn read_xlsx(mut book: Xlsx<Cursor<&[u8]>>, out: &mut Out) -> Result<(), Status> {
    for name in book.sheet_names() {
        let mut cells = match book.worksheet_cells_reader(&name) {
            Ok(cells) => cells,
            // A sheet that is only a chart.
            Err(XlsxError::NotAWorksheet(_)) => continue,
            Err(error) => return Err(xlsx_status(error)),
        };
        let mut sheet = Sheet::new(&name);
        while let Some(cell) = cells.next_cell().map_err(xlsx_status)? {
            let (row, column) = cell.get_position();
            if !sheet.add(row, column, &value(&cell.get_value().clone().into()), out) {
                break;
            }
        }
        if !sheet.finish(out) {
            break;
        }
    }
    Ok(())
}

fn read_ranges<'a, R: Reader<Cursor<&'a [u8]>>>(mut book: R, out: &mut Out) -> Result<(), Status> {
    for name in book.sheet_names() {
        // As above, a sheet without cells.
        let Ok(range) = book.worksheet_range(&name) else { continue };
        let (top, left) = range.start().unwrap_or_default();
        let mut sheet = Sheet::new(&name);
        for (row, column, data) in range.used_cells() {
            if !sheet.add(top + row as u32, left + column as u32, &value(data), out) {
                break;
            }
        }
        if !sheet.finish(out) {
            break;
        }
    }
    Ok(())
}

struct Sheet {
    name: String,
    rows: String,
    cells: Vec<String>,
    cells_len: usize,
    row: u32,
    next_column: u32,
}

impl Sheet {
    fn new(name: &str) -> Self {
        Sheet { name: name.to_string(), rows: String::new(), cells: Vec::new(), cells_len: 0, row: 0, next_column: 0 }
    }

    /// Adds a cell. False when the limits are reached.
    fn add(&mut self, row: u32, column: u32, text: &str, out: &mut Out) -> bool {
        if row != self.row {
            self.end_row();
            self.row = row;
        }
        if !text.is_empty() {
            let gap = column.saturating_sub(self.next_column);
            let empty = if gap > GAP { 1 } else { gap };
            self.cells.extend((0..empty).map(|_| String::new()));
            self.cells.push(text.to_string());
            self.cells_len += text.len() + 3;
            self.next_column = column.saturating_add(1);
        }
        !out.stop(self.rows.len() + self.cells_len)
    }

    fn end_row(&mut self) {
        let row = row(&std::mem::take(&mut self.cells));
        if !row.is_empty() {
            self.rows.push('\n');
            self.rows.push_str(&row);
        }
        self.cells_len = 0;
        self.next_column = 0;
    }

    /// Hands the sheet over. False when the limits are reached.
    fn finish(mut self, out: &mut Out) -> bool {
        self.end_row();
        if !self.rows.is_empty() {
            out.add(None, &format!("## {}\n{}", self.name, self.rows));
        }
        !out.stop(0)
    }
}

fn value(data: &Data) -> String {
    match data {
        Data::Empty => String::new(),
        Data::Float(number) => plain_number(*number),
        Data::Bool(true) => "TRUE".to_string(),
        Data::Bool(false) => "FALSE".to_string(),
        Data::DateTime(date) => plain_date(date),
        Data::DateTimeIso(date) => date.trim_end_matches("T00:00:00").replace('T', " "),
        Data::Error(error) => error.to_string(),
        other => other.as_string().unwrap_or_default(),
    }
}

/// With the 15 digits that Excel shows, so that 0.1 + 0.2 is 0.3.
fn plain_number(number: f64) -> String {
    let rounded: f64 = format!("{number:.14e}").parse().unwrap_or(number);
    if rounded != 0.0 && !(1e-9..1e15).contains(&rounded.abs()) {
        format!("{rounded:e}")
    } else {
        rounded.to_string()
    }
}

fn plain_date(date: &ExcelDateTime) -> String {
    let days = date.as_f64();
    if date.is_duration() {
        let seconds = (days * 86_400.0).round() as i64;
        let sign = if seconds < 0 { "-" } else { "" };
        let seconds = seconds.unsigned_abs();
        return format!("{sign}{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60);
    }
    let (year, month, day, hour, minute, second, _) = date.to_ymd_hms_milli();
    let mut time = format!("{hour:02}:{minute:02}");
    if second > 0 {
        time += &format!(":{second:02}");
    }
    if days < 1.0 {
        time
    } else if days.fract() == 0.0 {
        format!("{year:04}-{month:02}-{day:02}")
    } else {
        format!("{year:04}-{month:02}-{day:02} {time}")
    }
}
