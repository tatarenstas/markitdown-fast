use std::path::PathBuf;

use markitdown_fast_core::{ConvertOptions, MarkItDown};
use pyo3::exceptions::{PyFileNotFoundError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;

type ConversionTuple = (Option<String>, String, String);
type BatchTuple = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

fn map_error(err: markitdown_fast_core::error::Error) -> PyErr {
    match err {
        markitdown_fast_core::error::Error::FileNotFound(p) => {
            PyFileNotFoundError::new_err(format!("File not found: {}", p.display()))
        }
        markitdown_fast_core::error::Error::UnsupportedFormat(f) => {
            PyValueError::new_err(format!("Unsupported format: {f}"))
        }
        other => PyRuntimeError::new_err(other.to_string()),
    }
}

#[pyfunction]
#[pyo3(signature = (path, include_frontmatter = false))]
fn convert_path(
    py: Python<'_>,
    path: String,
    include_frontmatter: bool,
) -> PyResult<ConversionTuple> {
    py.detach(move || {
        let md = MarkItDown::with_options(ConvertOptions {
            include_frontmatter,
        });
        let res = md.convert_path(&path).map_err(map_error)?;
        Ok((res.title, res.text_content, res.format))
    })
}

#[pyfunction]
#[pyo3(signature = (data, extension = None, mime_type = None, include_frontmatter = false))]
fn convert_bytes(
    py: Python<'_>,
    data: &[u8],
    extension: Option<String>,
    mime_type: Option<String>,
    include_frontmatter: bool,
) -> PyResult<ConversionTuple> {
    let owned = data.to_vec();
    py.detach(move || {
        let md = MarkItDown::with_options(ConvertOptions {
            include_frontmatter,
        });
        let res = md
            .convert_bytes(&owned, extension.as_deref(), mime_type.as_deref())
            .map_err(map_error)?;
        Ok((res.title, res.text_content, res.format))
    })
}

#[pyfunction]
#[pyo3(signature = (paths, max_workers = None, include_frontmatter = false))]
fn convert_batch(
    py: Python<'_>,
    paths: Vec<String>,
    max_workers: Option<usize>,
    include_frontmatter: bool,
) -> PyResult<Vec<BatchTuple>> {
    py.detach(move || {
        let md = MarkItDown::with_options(ConvertOptions {
            include_frontmatter,
        });
        let path_bufs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        let results = md.convert_batch(&path_bufs, max_workers);
        Ok(results
            .into_iter()
            .map(|item| {
                let path_str = item.path.to_string_lossy().into_owned();
                match item.result {
                    Some(r) => (
                        path_str,
                        r.title,
                        Some(r.text_content),
                        Some(r.format),
                        None,
                    ),
                    None => (path_str, None, None, None, item.error),
                }
            })
            .collect())
    })
}

#[pyfunction]
#[pyo3(signature = (directory, max_workers = None, include_frontmatter = false))]
fn convert_directory(
    py: Python<'_>,
    directory: String,
    max_workers: Option<usize>,
    include_frontmatter: bool,
) -> PyResult<Vec<BatchTuple>> {
    py.detach(move || {
        let md = MarkItDown::with_options(ConvertOptions {
            include_frontmatter,
        });
        let results = md
            .convert_directory(&directory, max_workers)
            .map_err(map_error)?;
        Ok(results
            .into_iter()
            .map(|item| {
                let path_str = item.path.to_string_lossy().into_owned();
                match item.result {
                    Some(r) => (
                        path_str,
                        r.title,
                        Some(r.text_content),
                        Some(r.format),
                        None,
                    ),
                    None => (path_str, None, None, None, item.error),
                }
            })
            .collect())
    })
}

/// Pure-Rust core extension for `markitdown-fast` (Free-Threaded / no-GIL ready).
#[pymodule(gil_used = false)]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_function(wrap_pyfunction!(convert_path, m)?)?;
    m.add_function(wrap_pyfunction!(convert_bytes, m)?)?;
    m.add_function(wrap_pyfunction!(convert_batch, m)?)?;
    m.add_function(wrap_pyfunction!(convert_directory, m)?)?;
    Ok(())
}
