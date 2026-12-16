//! Reads the owner's own spreadsheets: Excel (xlsx or xls) or CSV, first sheet, as rows of text.
//! The header row is found by the column names asked for, so her own layouts work as they are.

use std::io::Cursor;

pub type Table = Vec<Vec<String>>;

fn cell_text(cell: &calamine::Data) -> String {
    match cell {
        calamine::Data::String(text) => text.trim().to_owned(),
        calamine::Data::Float(value) if value.fract() == 0.0 && value.abs() < 1e15 => format!("{}", *value as i64),
        calamine::Data::Float(value) => format!("{value}"),
        calamine::Data::Int(value) => value.to_string(),
        calamine::Data::Bool(value) => if *value { "yes".to_owned() } else { "no".to_owned() },
        calamine::Data::DateTime(value) => crate::sheet::excel_day(value.as_f64()),
        calamine::Data::DateTimeIso(text) => text.chars().take(10).collect(),
        _ => String::new(),
    }
}

/// An Excel serial day as YYYY-MM-DD.
pub fn excel_day(serial: f64) -> String {
    let days = serial.floor() as i64 - 25_569;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn csv(text: &str) -> Table {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, _) => field.push(c),
            (false, '"') => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut field).trim().to_owned()),
            (false, '\n') => {
                row.push(std::mem::take(&mut field).trim().to_owned());
                rows.push(std::mem::take(&mut row));
            }
            (false, '\r') => {}
            (false, _) => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field.trim().to_owned());
        rows.push(row);
    }
    rows
}

/// The first sheet of a workbook, or a CSV file, as text rows.
pub fn read(bytes: &[u8]) -> Result<Table, String> {
    use calamine::Reader;
    if bytes.starts_with(b"PK") || bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        let mut book = calamine::open_workbook_auto_from_rs(Cursor::new(bytes.to_vec())).map_err(|_| "That file is not a workbook FAB Intel can read.".to_owned())?;
        let range = book.worksheet_range_at(0).ok_or("The workbook has no sheet.")?.map_err(|e| e.to_string())?;
        return Ok(range.rows().map(|row| row.iter().map(cell_text).collect()).collect());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Save the file as Excel (.xlsx) or CSV.".to_owned())?;
    Ok(csv(text))
}

/// The header row and, for each wanted column, the index of the first header that matches one of
/// its names (case and spacing ignored, a name may be the start of the header). The header row is
/// the first of the top 30 rows where at least `min` wanted columns match.
pub fn header(table: &Table, wanted: &[&[&str]], min: usize) -> Option<(usize, Vec<Option<usize>>)> {
    let norm = |text: &str| text.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    for (at, row) in table.iter().enumerate().take(30) {
        let cells: Vec<String> = row.iter().map(|cell| norm(cell)).collect();
        let found: Vec<Option<usize>> = wanted
            .iter()
            .map(|names| names.iter().find_map(|name| cells.iter().position(|cell| !cell.is_empty() && (cell == name || cell.starts_with(&format!("{name} ")) || cell.starts_with(&format!("{name}("))))))
            .collect();
        if found.iter().filter(|index| index.is_some()).count() >= min {
            return Some((at, found));
        }
    }
    None
}

/// A money cell as cents: $1,234.50, (12.00) and -12 all read.
pub fn cents(text: &str) -> Option<i64> {
    let clean: String = text.trim().chars().filter(|c| !matches!(c, '$' | ',' | ' ')).collect();
    if clean.is_empty() {
        return None;
    }
    let (negative, clean) = match clean.strip_prefix('(').and_then(|rest| rest.strip_suffix(')')) {
        Some(inner) => (true, inner.to_owned()),
        None => (false, clean),
    };
    let value: f64 = clean.parse().ok()?;
    let cents = (value * 100.0).round() as i64;
    Some(if negative { -cents } else { cents })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_with_quotes_and_a_header_found_by_name() {
        let table = read(b"Report,,\nVendor Name,Phone,\"Products, notes\"\n\"SYNTHETIC Wear, Inc.\",555,\"Tees, \"\"blank\"\" hats\"\n").unwrap();
        assert_eq!(table[2][0], "SYNTHETIC Wear, Inc.");
        assert_eq!(table[2][2], "Tees, \"blank\" hats");
        let (at, cols) = header(&table, &[&["vendor name", "vendor"], &["phone"], &["website"]], 2).unwrap();
        assert_eq!((at, cols), (1, vec![Some(0), Some(1), None]));
        assert_eq!((cents("$1,234.50"), cents("(12.00)"), cents("")), (Some(123_450), Some(-1_200), None));
        assert_eq!(excel_day(46_209.0), "2026-07-06");
    }
}
