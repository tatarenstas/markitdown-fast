pub mod archive;
pub mod csv;
pub mod docx;
pub mod epub;
pub mod html;
pub mod pdf;
pub mod pptx;
pub mod spreadsheet;
pub mod structured;

use crate::detect::{detect_format, DocumentFormat};
use crate::error::{Error, Result};
use crate::{ConversionResult, ConvertOptions};

pub(crate) fn convert_bytes_inner(
    bytes: &[u8],
    extension_hint: Option<&str>,
    mime_hint: Option<&str>,
    options: &ConvertOptions,
    zip_depth: usize,
) -> Result<ConversionResult> {
    let format = detect_format(bytes, extension_hint, mime_hint).ok_or_else(|| {
        Error::UnsupportedFormat(
            extension_hint
                .or(mime_hint)
                .unwrap_or("unknown binary")
                .to_string(),
        )
    })?;

    match format {
        DocumentFormat::Pdf => pdf::convert_pdf(bytes, options),
        DocumentFormat::Docx => docx::convert_docx(bytes, options),
        DocumentFormat::Pptx => pptx::convert_pptx(bytes, options),
        DocumentFormat::Xlsx => spreadsheet::convert_spreadsheet(bytes, "xlsx", options),
        DocumentFormat::Xls => spreadsheet::convert_spreadsheet(bytes, "xls", options),
        DocumentFormat::Xlsb => spreadsheet::convert_spreadsheet(bytes, "xlsb", options),
        DocumentFormat::Ods => spreadsheet::convert_spreadsheet(bytes, "ods", options),
        DocumentFormat::Html => html::convert_html(bytes, options),
        DocumentFormat::Epub => epub::convert_epub(bytes, options),
        DocumentFormat::Csv => csv::convert_csv(bytes, b',', options),
        DocumentFormat::Tsv => csv::convert_csv(bytes, b'\t', options),
        DocumentFormat::Zip => archive::convert_zip(bytes, options, zip_depth),
        DocumentFormat::Json
        | DocumentFormat::Xml
        | DocumentFormat::Yaml
        | DocumentFormat::Markdown
        | DocumentFormat::PlainText => structured::convert_structured(bytes, format, options),
    }
}
