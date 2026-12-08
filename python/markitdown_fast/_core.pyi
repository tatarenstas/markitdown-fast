"""Type stubs for the native Rust `_core` extension module."""

from typing import Optional

__version__: str

def convert_path(
    path: str,
    include_frontmatter: bool = False,
) -> tuple[Optional[str], str, str]: ...

def convert_bytes(
    data: bytes,
    extension: Optional[str] = None,
    mime_type: Optional[str] = None,
    include_frontmatter: bool = False,
) -> tuple[Optional[str], str, str]: ...

def convert_batch(
    paths: list[str],
    max_workers: Optional[int] = None,
    include_frontmatter: bool = False,
) -> list[tuple[str, Optional[str], Optional[str], Optional[str], Optional[str]]]: ...

def convert_directory(
    directory: str,
    max_workers: Optional[int] = None,
    include_frontmatter: bool = False,
) -> list[tuple[str, Optional[str], Optional[str], Optional[str], Optional[str]]]: ...
