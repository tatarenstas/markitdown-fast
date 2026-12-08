use htmd::HtmlToMarkdown;

use crate::converters::pdf::normalize_markdown;
use crate::error::{Error, Result};
use crate::{ConversionResult, ConvertOptions};

/// Convert HTML bytes to clean Markdown, stripping `<script>`, `<style>`, `<noscript>`, and `<svg>`.
pub fn convert_html(bytes: &[u8], _options: &ConvertOptions) -> Result<ConversionResult> {
    let html = String::from_utf8_lossy(bytes);
    let title = extract_html_title(&html);

    let converter = HtmlToMarkdown::builder()
        .skip_tags(vec!["script", "style", "noscript", "svg", "iframe", "head"])
        .build();

    let markdown = converter
        .convert(html.as_ref())
        .map_err(|e| Error::ParseError {
            format: "html",
            message: e.to_string(),
        })?;

    Ok(ConversionResult {
        title,
        text_content: normalize_markdown(&markdown),
        format: "html".to_string(),
    })
}

fn extract_html_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start_tag = lower.find("<title")?;
    let after_open = lower[start_tag..].find('>')? + start_tag + 1;
    let end_tag = lower[after_open..].find("</title>")? + after_open;
    let raw = html.get(after_open..end_tag)?.trim();
    if raw.is_empty() {
        None
    } else {
        Some(decode_basic_entities(raw))
    }
}

fn decode_basic_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}
