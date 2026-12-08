"""Blazing-fast, pure-Rust drop-in replacement for Microsoft MarkItDown."""

from __future__ import annotations

from dataclasses import dataclass
from os import PathLike
from pathlib import Path
from typing import Any, BinaryIO, Optional, Sequence, Union

from ._core import (
    __version__,
    convert_batch as _convert_batch,
    convert_bytes as _convert_bytes,
    convert_directory as _convert_directory,
    convert_path as _convert_path,
)

__all__ = [
    "__version__",
    "MarkItDown",
    "DocumentConverterResult",
    "StreamInfo",
    "BatchConversionResult",
    "convert",
    "convert_batch",
    "convert_directory",
]


@dataclass
class StreamInfo:
    """Metadata hints for stream conversion (compatible with microsoft/markitdown)."""

    mimetype: Optional[str] = None
    extension: Optional[str] = None
    charset: Optional[str] = None
    filename: Optional[str] = None
    local_path: Optional[str] = None
    url: Optional[str] = None


@dataclass
class DocumentConverterResult:
    """Result of converting a single document to Markdown."""

    text_content: str
    title: Optional[str] = None
    format: Optional[str] = None

    @property
    def markdown(self) -> str:
        """Alias for ``text_content`` (matching microsoft/markitdown)."""
        return self.text_content

    def __str__(self) -> str:
        return self.text_content


@dataclass
class BatchConversionResult:
    """Result item returned by parallel batch conversions."""

    path: str
    result: Optional[DocumentConverterResult] = None
    error: Optional[str] = None

    @property
    def ok(self) -> bool:
        return self.result is not None and self.error is None


SourceType = Union[str, PathLike[str], BinaryIO, bytes, bytearray]


class MarkItDown:
    """Drop-in Rust-powered replacement for ``markitdown.MarkItDown``.

    Example::

        from markitdown_fast import MarkItDown

        md = MarkItDown()
        result = md.convert("report.pdf")
        print(result.text_content)

        # Parallel batch conversion across all CPU cores (GIL-free):
        results = md.convert_batch(["a.pdf", "b.docx", "c.xlsx"])
    """

    def __init__(
        self,
        *,
        include_frontmatter: bool = False,
        enable_builtins: bool = True,
        enable_plugins: bool = False,
        **kwargs: Any,
    ) -> None:
        self.include_frontmatter = include_frontmatter
        self.enable_builtins = enable_builtins
        self.enable_plugins = enable_plugins
        self._extra_kwargs = kwargs

    def convert(
        self,
        source: SourceType,
        *,
        stream_info: Optional[StreamInfo] = None,
        file_extension: Optional[str] = None,
        mime_type: Optional[str] = None,
        **kwargs: Any,
    ) -> DocumentConverterResult:
        """Convert a file path, binary stream, or bytes object to Markdown."""
        if isinstance(source, (str, PathLike)):
            return self.convert_local(
                source,
                stream_info=stream_info,
                file_extension=file_extension,
                **kwargs,
            )
        return self.convert_stream(
            source,
            stream_info=stream_info,
            file_extension=file_extension,
            mime_type=mime_type,
            **kwargs,
        )

    def convert_local(
        self,
        path: Union[str, PathLike[str]],
        *,
        stream_info: Optional[StreamInfo] = None,
        file_extension: Optional[str] = None,
        **kwargs: Any,
    ) -> DocumentConverterResult:
        """Convert a local file on disk to Markdown."""
        path_str = str(Path(path))
        if file_extension or (stream_info and (stream_info.extension or stream_info.mimetype)):
            data = Path(path_str).read_bytes()
            ext = file_extension or (stream_info.extension if stream_info else None)
            mime = stream_info.mimetype if stream_info else None
            title, text, fmt = _convert_bytes(data, ext, mime, self.include_frontmatter)
        else:
            title, text, fmt = _convert_path(path_str, self.include_frontmatter)
        return DocumentConverterResult(text_content=text, title=title, format=fmt)

    def convert_stream(
        self,
        stream: Union[BinaryIO, bytes, bytearray],
        *,
        stream_info: Optional[StreamInfo] = None,
        file_extension: Optional[str] = None,
        mime_type: Optional[str] = None,
        **kwargs: Any,
    ) -> DocumentConverterResult:
        """Convert a binary stream or raw bytes to Markdown."""
        if isinstance(stream, (bytes, bytearray)):
            data = bytes(stream)
        elif hasattr(stream, "read"):
            raw = stream.read()
            data = raw.encode("utf-8") if isinstance(raw, str) else bytes(raw)
        else:
            raise TypeError(f"Unsupported stream type: {type(stream)!r}")

        ext = file_extension
        mime = mime_type
        if stream_info is not None:
            ext = ext or stream_info.extension
            mime = mime or stream_info.mimetype
            if not ext and stream_info.filename:
                ext = Path(stream_info.filename).suffix or None

        title, text, fmt = _convert_bytes(data, ext, mime, self.include_frontmatter)
        return DocumentConverterResult(text_content=text, title=title, format=fmt)

    def convert_batch(
        self,
        paths: Sequence[Union[str, PathLike[str]]],
        *,
        max_workers: Optional[int] = None,
    ) -> list[BatchConversionResult]:
        """Convert multiple local files in parallel across CPU cores (GIL-free Rayon)."""
        path_strs = [str(Path(p)) for p in paths]
        raw_results = _convert_batch(path_strs, max_workers, self.include_frontmatter)
        return [_tuple_to_batch_result(item) for item in raw_results]

    def convert_directory(
        self,
        directory: Union[str, PathLike[str]],
        *,
        max_workers: Optional[int] = None,
    ) -> list[BatchConversionResult]:
        """Recursively convert all supported files in a directory in parallel."""
        raw_results = _convert_directory(
            str(Path(directory)), max_workers, self.include_frontmatter
        )
        return [_tuple_to_batch_result(item) for item in raw_results]


def _tuple_to_batch_result(
    item: tuple[str, Optional[str], Optional[str], Optional[str], Optional[str]],
) -> BatchConversionResult:
    path, title, text, fmt, error = item
    if text is not None:
        return BatchConversionResult(
            path=path,
            result=DocumentConverterResult(text_content=text, title=title, format=fmt),
            error=None,
        )
    return BatchConversionResult(path=path, result=None, error=error)


def convert(source: SourceType, **kwargs: Any) -> DocumentConverterResult:
    """Convenience function to convert a single file or stream."""
    return MarkItDown().convert(source, **kwargs)


def convert_batch(
    paths: Sequence[Union[str, PathLike[str]]],
    *,
    max_workers: Optional[int] = None,
) -> list[BatchConversionResult]:
    """Convenience function to convert multiple files in parallel."""
    return MarkItDown().convert_batch(paths, max_workers=max_workers)


def convert_directory(
    directory: Union[str, PathLike[str]],
    *,
    max_workers: Optional[int] = None,
) -> list[BatchConversionResult]:
    """Convenience function to convert a directory in parallel."""
    return MarkItDown().convert_directory(directory, max_workers=max_workers)
