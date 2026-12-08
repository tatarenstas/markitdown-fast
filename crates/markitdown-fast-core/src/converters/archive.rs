use std::io::{Cursor, Read};
use std::path::Path;

use zip::ZipArchive;

use crate::converters::convert_bytes_inner;
use crate::converters::pdf::normalize_markdown;
use crate::detect::extension_from_path;
use crate::error::{Error, Result};
use crate::{ConversionResult, ConvertOptions};

const MAX_ARCHIVE_DEPTH: usize = 4;
const MAX_ENTRIES: usize = 500;
const MAX_ENTRY_BYTES: u64 = 50 * 1024 * 1024; // 50 MB
const MAX_TOTAL_BYTES: u64 = 200 * 1024 * 1024; // 200 MB

/// Recursively convert files inside a `.zip` archive to Markdown with zip-bomb protections.
pub fn convert_zip(
    bytes: &[u8],
    options: &ConvertOptions,
    depth: usize,
) -> Result<ConversionResult> {
    if depth >= MAX_ARCHIVE_DEPTH {
        return Err(Error::ArchiveLimit(format!(
            "maximum nested archive depth ({MAX_ARCHIVE_DEPTH}) reached"
        )));
    }

    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor).map_err(|e| Error::ParseError {
        format: "zip",
        message: e.to_string(),
    })?;

    if archive.len() > MAX_ENTRIES {
        return Err(Error::ArchiveLimit(format!(
            "archive contains {} entries (limit {MAX_ENTRIES})",
            archive.len()
        )));
    }

    let mut out = String::new();
    let mut total_read: u64 = 0;

    for i in 0..archive.len() {
        let mut entry = match archive.by_index(i) {
            Ok(e) => e,
            Err(_) => continue,
        };
        if entry.is_dir() {
            continue;
        }

        let Ok(raw_name) = entry.name() else {
            continue;
        };
        let name = raw_name.into_owned();
        if name.starts_with("__MACOSX/") || name.ends_with("/.DS_Store") || name == ".DS_Store" {
            continue;
        }

        if entry.size() > MAX_ENTRY_BYTES {
            continue;
        }

        let mut data = Vec::with_capacity((entry.size() as usize).min(1024 * 1024));
        let mut limited = (&mut entry).take(MAX_ENTRY_BYTES + 1);
        if limited.read_to_end(&mut data).is_err() {
            continue;
        }
        if data.len() as u64 > MAX_ENTRY_BYTES {
            continue;
        }
        total_read += data.len() as u64;
        if total_read > MAX_TOTAL_BYTES {
            return Err(Error::ArchiveLimit(
                "total uncompressed archive size exceeded 200 MB limit".to_string(),
            ));
        }

        let ext = extension_from_path(Path::new(&name));
        if let Ok(res) = convert_bytes_inner(&data, ext.as_deref(), None, options, depth + 1) {
            if !res.text_content.trim().is_empty() {
                out.push_str(&format!("## File: {name}\n\n"));
                out.push_str(&res.text_content);
                out.push_str("\n\n");
            }
        }
    }

    Ok(ConversionResult {
        title: None,
        text_content: normalize_markdown(&out),
        format: "zip".to_string(),
    })
}
