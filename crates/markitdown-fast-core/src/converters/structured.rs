use crate::converters::pdf::extract_first_heading;
use crate::detect::DocumentFormat;
use crate::error::Result;
use crate::{ConversionResult, ConvertOptions};

/// Convert structured text formats (JSON, XML, YAML, Markdown, PlainText).
pub fn convert_structured(
    bytes: &[u8],
    format: DocumentFormat,
    _options: &ConvertOptions,
) -> Result<ConversionResult> {
    let text = String::from_utf8_lossy(bytes)
        .trim_start_matches('\u{feff}')
        .to_string();

    match format {
        DocumentFormat::Json => {
            let formatted = match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(val) => serde_json::to_string_pretty(&val).unwrap_or(text),
                Err(_) => text,
            };
            Ok(ConversionResult {
                title: None,
                text_content: format!("```json\n{}\n```", formatted.trim()),
                format: "json".to_string(),
            })
        }
        DocumentFormat::Xml => Ok(ConversionResult {
            title: None,
            text_content: format!("```xml\n{}\n```", text.trim()),
            format: "xml".to_string(),
        }),
        DocumentFormat::Yaml => Ok(ConversionResult {
            title: None,
            text_content: format!("```yaml\n{}\n```", text.trim()),
            format: "yaml".to_string(),
        }),
        DocumentFormat::Markdown => {
            let trimmed = text.trim().to_string();
            let title = extract_first_heading(&trimmed);
            Ok(ConversionResult {
                title,
                text_content: trimmed,
                format: "md".to_string(),
            })
        }
        _ => Ok(ConversionResult {
            title: None,
            text_content: text.trim_end().to_string(),
            format: "txt".to_string(),
        }),
    }
}
