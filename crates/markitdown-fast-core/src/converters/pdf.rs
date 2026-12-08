use crate::error::{Error, Result};
use crate::{ConversionResult, ConvertOptions};

/// Convert PDF bytes to Markdown using `pdf_oxide`.
pub fn convert_pdf(bytes: &[u8], _options: &ConvertOptions) -> Result<ConversionResult> {
    let doc =
        pdf_oxide::PdfDocument::from_bytes(bytes.to_vec()).map_err(|e| Error::ParseError {
            format: "pdf",
            message: e.to_string(),
        })?;

    let conv_opts = pdf_oxide::converters::ConversionOptions::default();
    let markdown = doc
        .to_markdown_all(&conv_opts)
        .map_err(|e| Error::ParseError {
            format: "pdf",
            message: e.to_string(),
        })?;

    let cleaned = normalize_markdown(&markdown);
    let title = extract_first_heading(&cleaned);

    Ok(ConversionResult {
        title,
        text_content: cleaned,
        format: "pdf".to_string(),
    })
}

pub(crate) fn normalize_markdown(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut consecutive_empty = 0usize;

    for line in input.lines() {
        let trimmed_end = line.trim_end();
        if trimmed_end.is_empty() {
            consecutive_empty += 1;
            if consecutive_empty <= 1 && !out.is_empty() {
                out.push('\n');
            }
        } else {
            consecutive_empty = 0;
            out.push_str(trimmed_end);
            out.push('\n');
        }
    }

    while out.ends_with("\n\n") {
        out.pop();
    }
    out.trim_matches('\n').to_string()
}

pub(crate) fn extract_first_heading(markdown: &str) -> Option<String> {
    for line in markdown.lines().take(20) {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("# ") {
            let heading = rest.trim();
            if !heading.is_empty() {
                return Some(heading.to_string());
            }
        }
    }
    None
}
