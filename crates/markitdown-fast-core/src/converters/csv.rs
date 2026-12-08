use crate::converters::spreadsheet::{escape_md_cell, render_markdown_table};
use crate::error::{Error, Result};
use crate::{ConversionResult, ConvertOptions};

/// Convert CSV or TSV bytes to a GFM Markdown table.
pub fn convert_csv(
    bytes: &[u8],
    delimiter: u8,
    _options: &ConvertOptions,
) -> Result<ConversionResult> {
    let format_name = if delimiter == b'\t' { "tsv" } else { "csv" };
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(false)
        .flexible(true)
        .from_reader(bytes);

    let mut rows: Vec<Vec<String>> = Vec::new();
    for record in reader.records() {
        let rec = record.map_err(|e| Error::ParseError {
            format: format_name,
            message: e.to_string(),
        })?;
        rows.push(rec.iter().map(escape_md_cell).collect());
    }

    let mut out = String::with_capacity(bytes.len());
    render_markdown_table(&rows, &mut out);

    Ok(ConversionResult {
        title: None,
        text_content: out.trim().to_string(),
        format: format_name.to_string(),
    })
}
