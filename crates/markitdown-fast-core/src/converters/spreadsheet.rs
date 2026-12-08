use std::io::Cursor;

use calamine::{open_workbook_auto_from_rs, Data, Reader};

use crate::error::{Error, Result};
use crate::{ConversionResult, ConvertOptions};

/// Convert Excel / ODS spreadsheets (`.xlsx`, `.xlsm`, `.xls`, `.xlsb`, `.ods`) to Markdown tables.
pub fn convert_spreadsheet(
    bytes: &[u8],
    format_name: &'static str,
    _options: &ConvertOptions,
) -> Result<ConversionResult> {
    let cursor = Cursor::new(bytes);
    let mut workbook = open_workbook_auto_from_rs(cursor).map_err(|e| Error::ParseError {
        format: format_name,
        message: e.to_string(),
    })?;

    let sheet_names = workbook.sheet_names();
    let mut output = String::with_capacity(bytes.len().min(64 * 1024));

    for (idx, name) in sheet_names.iter().enumerate() {
        if let Ok(range) = workbook.worksheet_range(name) {
            if idx > 0 && !output.is_empty() {
                output.push_str("\n\n");
            }
            output.push_str("## ");
            output.push_str(name);
            output.push_str("\n\n");

            let rows: Vec<Vec<String>> = range
                .rows()
                .map(|row| row.iter().map(format_cell).collect())
                .collect();

            render_markdown_table(&rows, &mut output);
        }
    }

    let title = sheet_names.first().cloned();
    Ok(ConversionResult {
        title,
        text_content: output.trim().to_string(),
        format: format_name.to_string(),
    })
}

fn format_cell(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => escape_md_cell(s),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            if f.fract() == 0.0 && f.abs() < 1e15 {
                format!("{:.0}", f)
            } else {
                f.to_string()
            }
        }
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => dt.to_string(),
        Data::DateTimeIso(s) | Data::DurationIso(s) => escape_md_cell(s),
        Data::Error(e) => format!("#{e:?}"),
    }
}

pub(crate) fn escape_md_cell(s: &str) -> String {
    s.trim()
        .replace('|', "\\|")
        .replace("\r\n", "<br>")
        .replace('\n', "<br>")
}

pub(crate) fn render_markdown_table(rows: &[Vec<String>], out: &mut String) {
    // Filter completely empty trailing rows
    let mut end_row = rows.len();
    while end_row > 0 && rows[end_row - 1].iter().all(|c| c.is_empty()) {
        end_row -= 1;
    }
    let rows = &rows[..end_row];
    if rows.is_empty() {
        return;
    }

    // Determine effective column count (trim empty trailing columns)
    let mut col_count = 0usize;
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            if !cell.is_empty() && i + 1 > col_count {
                col_count = i + 1;
            }
        }
    }
    if col_count == 0 {
        return;
    }

    // Header row
    out.push('|');
    for c in 0..col_count {
        out.push(' ');
        if let Some(val) = rows[0].get(c) {
            out.push_str(val);
        }
        out.push_str(" |");
    }
    out.push('\n');

    // Separator row
    out.push('|');
    for _ in 0..col_count {
        out.push_str(" --- |");
    }
    out.push('\n');

    // Data rows
    for row in &rows[1..] {
        out.push('|');
        for c in 0..col_count {
            out.push(' ');
            if let Some(val) = row.get(c) {
                out.push_str(val);
            }
            out.push_str(" |");
        }
        out.push('\n');
    }
}
