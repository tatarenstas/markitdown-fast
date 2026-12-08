use std::io::{Cursor, Read};
use std::path::Path;

/// Document formats supported by `markitdown-fast`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DocumentFormat {
    Pdf,
    Docx,
    Pptx,
    Xlsx,
    Xls,
    Xlsb,
    Ods,
    Html,
    Epub,
    Csv,
    Tsv,
    Json,
    Xml,
    Yaml,
    Zip,
    Markdown,
    PlainText,
}

impl DocumentFormat {
    /// Canonical lowercase file extension (without leading dot).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Docx => "docx",
            Self::Pptx => "pptx",
            Self::Xlsx => "xlsx",
            Self::Xls => "xls",
            Self::Xlsb => "xlsb",
            Self::Ods => "ods",
            Self::Html => "html",
            Self::Epub => "epub",
            Self::Csv => "csv",
            Self::Tsv => "tsv",
            Self::Json => "json",
            Self::Xml => "xml",
            Self::Yaml => "yaml",
            Self::Zip => "zip",
            Self::Markdown => "md",
            Self::PlainText => "txt",
        }
    }

    /// Detect format from a file extension string (with or without leading dot).
    pub fn from_extension(ext: &str) -> Option<Self> {
        let normalized = ext.trim().trim_start_matches('.').to_ascii_lowercase();
        match normalized.as_str() {
            "pdf" => Some(Self::Pdf),
            "docx" => Some(Self::Docx),
            "pptx" => Some(Self::Pptx),
            "xlsx" | "xlsm" => Some(Self::Xlsx),
            "xls" => Some(Self::Xls),
            "xlsb" => Some(Self::Xlsb),
            "ods" => Some(Self::Ods),
            "html" | "htm" | "xhtml" => Some(Self::Html),
            "epub" => Some(Self::Epub),
            "csv" => Some(Self::Csv),
            "tsv" => Some(Self::Tsv),
            "json" | "jsonl" | "ndjson" => Some(Self::Json),
            "xml" | "rss" | "atom" | "svg" => Some(Self::Xml),
            "yaml" | "yml" => Some(Self::Yaml),
            "zip" => Some(Self::Zip),
            "md" | "markdown" | "mdx" => Some(Self::Markdown),
            "txt" | "text" | "log" | "rst" | "ini" | "toml" | "cfg" | "py" | "rs" | "js" | "ts"
            | "sql" | "sh" => Some(Self::PlainText),
            _ => None,
        }
    }

    /// Detect format from MIME type string (e.g. `application/pdf`).
    pub fn from_mime(mime: &str) -> Option<Self> {
        let base = mime.split(';').next()?.trim().to_ascii_lowercase();
        match base.as_str() {
            "application/pdf" => Some(Self::Pdf),
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => {
                Some(Self::Docx)
            }
            "application/vnd.openxmlformats-officedocument.presentationml.presentation" => {
                Some(Self::Pptx)
            }
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => Some(Self::Xlsx),
            "application/vnd.ms-excel" => Some(Self::Xls),
            "application/vnd.ms-excel.sheet.binary.macroenabled.12" => Some(Self::Xlsb),
            "application/vnd.oasis.opendocument.spreadsheet" => Some(Self::Ods),
            "text/html" | "application/xhtml+xml" => Some(Self::Html),
            "application/epub+zip" => Some(Self::Epub),
            "text/csv" => Some(Self::Csv),
            "text/tab-separated-values" => Some(Self::Tsv),
            "application/json" | "application/x-ndjson" => Some(Self::Json),
            "application/xml" | "text/xml" | "application/rss+xml" | "application/atom+xml" => {
                Some(Self::Xml)
            }
            "application/x-yaml" | "text/yaml" => Some(Self::Yaml),
            "application/zip" | "application/x-zip-compressed" => Some(Self::Zip),
            "text/markdown" => Some(Self::Markdown),
            "text/plain" => Some(Self::PlainText),
            _ => None,
        }
    }
}

/// Detect document format using extension hint, MIME hint, and magic-byte sniffing.
pub fn detect_format(
    bytes: &[u8],
    extension_hint: Option<&str>,
    mime_hint: Option<&str>,
) -> Option<DocumentFormat> {
    if let Some(ext) = extension_hint {
        if let Some(fmt) = DocumentFormat::from_extension(ext) {
            return Some(fmt);
        }
    }
    if let Some(mime) = mime_hint {
        if let Some(fmt) = DocumentFormat::from_mime(mime) {
            return Some(fmt);
        }
    }
    sniff_magic_bytes(bytes)
}

/// Extract lowercase extension from a path if present.
pub fn extension_from_path(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
}

/// Sniff format from file header magic bytes and ZIP internal structure (OOXML / EPUB / ODS).
pub fn sniff_magic_bytes(bytes: &[u8]) -> Option<DocumentFormat> {
    if bytes.is_empty() {
        return Some(DocumentFormat::PlainText);
    }

    // PDF: %PDF-
    if bytes.starts_with(b"%PDF-") {
        return Some(DocumentFormat::Pdf);
    }

    // Legacy OLE2 Compound Document (XLS)
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        return Some(DocumentFormat::Xls);
    }

    // ZIP container: distinguish DOCX, PPTX, XLSX, XLSB, ODS, EPUB, or generic ZIP
    if bytes.starts_with(&[0x50, 0x4B, 0x03, 0x04]) || bytes.starts_with(&[0x50, 0x4B, 0x05, 0x06])
    {
        return sniff_zip_subtype(bytes);
    }

    // Text-based sniffing on trimmed leading bytes
    let prefix_len = bytes.len().min(2048);
    if let Ok(text) = std::str::from_utf8(&bytes[..prefix_len]) {
        let trimmed = text.trim_start_matches('\u{feff}').trim_start();
        let lower = trimmed.to_ascii_lowercase();

        if lower.starts_with("<!doctype html")
            || lower.starts_with("<html")
            || lower.contains("<head>")
            || lower.contains("<body")
        {
            return Some(DocumentFormat::Html);
        }
        if lower.starts_with("<?xml") {
            return Some(DocumentFormat::Xml);
        }
        if (trimmed.starts_with('{') || trimmed.starts_with('['))
            && serde_json::from_slice::<serde_json::Value>(bytes).is_ok()
        {
            return Some(DocumentFormat::Json);
        }
        return Some(DocumentFormat::PlainText);
    }

    None
}

fn sniff_zip_subtype(bytes: &[u8]) -> Option<DocumentFormat> {
    let cursor = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor).ok()?;

    // Check mimetype entry (EPUB / ODS)
    if let Ok(mut mime_file) = archive.by_name("mimetype") {
        let mut mime_buf = String::new();
        if mime_file.read_to_string(&mut mime_buf).is_ok() {
            let trimmed = mime_buf.trim();
            if trimmed == "application/epub+zip" {
                return Some(DocumentFormat::Epub);
            }
            if trimmed == "application/vnd.oasis.opendocument.spreadsheet" {
                return Some(DocumentFormat::Ods);
            }
        }
    }

    let mut has_word = false;
    let mut has_ppt = false;
    let mut has_xl = false;
    let mut has_xlsb = false;

    for i in 0..archive.len() {
        if let Ok(file) = archive.by_index_raw(i) {
            let Ok(name) = file.name() else { continue };
            if name == "word/document.xml" || name.starts_with("word/") {
                has_word = true;
                break;
            }
            if name == "ppt/presentation.xml" || name.starts_with("ppt/") {
                has_ppt = true;
                break;
            }
            if name == "xl/workbook.bin" {
                has_xlsb = true;
                break;
            }
            if name == "xl/workbook.xml" || name.starts_with("xl/") {
                has_xl = true;
                break;
            }
        }
    }

    if has_word {
        Some(DocumentFormat::Docx)
    } else if has_ppt {
        Some(DocumentFormat::Pptx)
    } else if has_xlsb {
        Some(DocumentFormat::Xlsb)
    } else if has_xl {
        Some(DocumentFormat::Xlsx)
    } else {
        Some(DocumentFormat::Zip)
    }
}
