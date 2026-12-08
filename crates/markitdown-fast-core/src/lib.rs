pub mod converters;
pub mod detect;
pub mod error;

use std::fs;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::converters::convert_bytes_inner;
use crate::detect::extension_from_path;
use crate::error::{Error, Result};

/// Conversion options.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConvertOptions {
    /// Include YAML frontmatter (`title`, `format`, `source`) at the top of output.
    pub include_frontmatter: bool,
}

/// Result of converting a single document to Markdown.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionResult {
    /// Optional document title extracted from metadata or first heading.
    pub title: Option<String>,
    /// Converted Markdown text content.
    pub text_content: String,
    /// Detected canonical format name (e.g., `"pdf"`, `"docx"`, `"xlsx"`).
    pub format: String,
}

impl ConversionResult {
    /// Alias matching `microsoft/markitdown`'s `.markdown` property.
    pub fn markdown(&self) -> &str {
        &self.text_content
    }
}

/// Item returned by parallel batch conversions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchResult {
    pub path: PathBuf,
    pub result: Option<ConversionResult>,
    pub error: Option<String>,
}

/// High-performance pure-Rust document-to-Markdown converter.
#[derive(Debug, Clone, Default)]
pub struct MarkItDown {
    options: ConvertOptions,
}

impl MarkItDown {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_options(options: ConvertOptions) -> Self {
        Self { options }
    }

    /// Convert a file on disk to Markdown.
    pub fn convert_path(&self, path: impl AsRef<Path>) -> Result<ConversionResult> {
        let path = path.as_ref();
        if !path.exists() {
            return Err(Error::FileNotFound(path.to_path_buf()));
        }
        let bytes = fs::read(path)?;
        let ext = extension_from_path(path);
        let mut res = convert_bytes_inner(&bytes, ext.as_deref(), None, &self.options, 0)?;
        if self.options.include_frontmatter {
            res.text_content = prepend_frontmatter(&res, Some(path));
        }
        Ok(res)
    }

    /// Convert raw bytes to Markdown, with optional file extension and/or MIME type hint.
    pub fn convert_bytes(
        &self,
        bytes: &[u8],
        extension_hint: Option<&str>,
        mime_hint: Option<&str>,
    ) -> Result<ConversionResult> {
        let mut res = convert_bytes_inner(bytes, extension_hint, mime_hint, &self.options, 0)?;
        if self.options.include_frontmatter {
            res.text_content = prepend_frontmatter(&res, None);
        }
        Ok(res)
    }

    /// Convert multiple files in parallel using Rayon across all CPU cores.
    pub fn convert_batch<P: AsRef<Path> + Sync>(
        &self,
        paths: &[P],
        max_workers: Option<usize>,
    ) -> Vec<BatchResult> {
        let run = || {
            paths
                .par_iter()
                .map(|p| {
                    let pb = p.as_ref().to_path_buf();
                    match self.convert_path(&pb) {
                        Ok(res) => BatchResult {
                            path: pb,
                            result: Some(res),
                            error: None,
                        },
                        Err(err) => BatchResult {
                            path: pb,
                            result: None,
                            error: Some(err.to_string()),
                        },
                    }
                })
                .collect()
        };

        if let Some(threads) = max_workers.filter(|&n| n > 0) {
            if let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(threads).build() {
                return pool.install(run);
            }
        }
        run()
    }

    /// Recursively discover and convert all supported files in a directory in parallel.
    pub fn convert_directory(
        &self,
        dir: impl AsRef<Path>,
        max_workers: Option<usize>,
    ) -> Result<Vec<BatchResult>> {
        let dir = dir.as_ref();
        if !dir.exists() {
            return Err(Error::FileNotFound(dir.to_path_buf()));
        }

        let files: Vec<PathBuf> = WalkDir::new(dir)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
            .map(|e| e.into_path())
            .filter(|p| {
                extension_from_path(p)
                    .and_then(|ext| detect::DocumentFormat::from_extension(&ext))
                    .is_some()
            })
            .collect();

        Ok(self.convert_batch(&files, max_workers))
    }
}

fn prepend_frontmatter(res: &ConversionResult, source: Option<&Path>) -> String {
    let mut fm = String::from("---\n");
    if let Some(ref title) = res.title {
        fm.push_str(&format!("title: \"{}\"\n", title.replace('"', "\\\"")));
    }
    fm.push_str(&format!("format: {}\n", res.format));
    if let Some(p) = source {
        fm.push_str(&format!("source: \"{}\"\n", p.display()));
    }
    fm.push_str("---\n\n");
    fm.push_str(&res.text_content);
    fm
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_html_and_strips_scripts() {
        let html = b"<html><head><title>Demo</title></head><body><script>bad()</script><h1>Hi</h1><p>Body</p></body></html>";
        let res = MarkItDown::new().convert_bytes(html, None, None).unwrap();
        assert_eq!(res.format, "html");
        assert_eq!(res.title.as_deref(), Some("Demo"));
        assert!(res.text_content.contains("Hi"));
        assert!(!res.text_content.contains("bad()"));
    }

    #[test]
    fn converts_csv_to_markdown_table() {
        let csv = b"a,b\n1,2\n3,4\n";
        let res = MarkItDown::new()
            .convert_bytes(csv, Some("csv"), None)
            .unwrap();
        assert_eq!(res.format, "csv");
        assert!(res.text_content.contains("| a | b |"));
        assert!(res.text_content.contains("| 3 | 4 |"));
    }

    #[test]
    fn converts_json_with_pretty_fences() {
        let json = br#"{"fast":true,"x":100}"#;
        let res = MarkItDown::new().convert_bytes(json, None, None).unwrap();
        assert_eq!(res.format, "json");
        assert!(res.text_content.starts_with("```json\n"));
        assert!(res.text_content.contains("\"fast\": true"));
    }

    #[test]
    fn includes_frontmatter_when_enabled() {
        let md = MarkItDown::with_options(ConvertOptions {
            include_frontmatter: true,
        });
        let res = md
            .convert_bytes(b"# Hello\n\nWorld", Some("md"), None)
            .unwrap();
        assert!(res.text_content.starts_with("---\n"));
        assert!(res.text_content.contains("title: \"Hello\""));
        assert!(res.text_content.contains("format: md"));
    }
}
