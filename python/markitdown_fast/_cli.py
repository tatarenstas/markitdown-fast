"""Python CLI entry point for `markitdown-fast` when installed via pip/uv."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from . import MarkItDown, __version__


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog="markitdown-fast",
        description="Blazing-fast pure-Rust drop-in replacement for Microsoft MarkItDown.",
    )
    parser.add_argument("input", nargs="?", help="Input file or directory (omit for stdin)")
    parser.add_argument("-o", "--output", help="Output file or directory")
    parser.add_argument("-x", "--extension", help="Extension hint for stdin (e.g. .pdf)")
    parser.add_argument("-m", "--mime-type", help="MIME type hint for stdin")
    parser.add_argument("--frontmatter", action="store_true", help="Prepend YAML frontmatter")
    parser.add_argument("-j", "--workers", type=int, default=None, help="Parallel worker threads")
    parser.add_argument("--json", action="store_true", help="Emit JSON output")
    parser.add_argument("-V", "--version", action="version", version=f"%(prog)s {__version__}")

    args = parser.parse_args(argv)
    md = MarkItDown(include_frontmatter=args.frontmatter)

    if args.input is None:
        data = sys.stdin.buffer.read()
        res = md.convert_stream(data, file_extension=args.extension, mime_type=args.mime_type)
        payload = (
            json.dumps(
                {"title": res.title, "format": res.format, "text_content": res.text_content},
                indent=2,
            )
            if args.json
            else res.text_content
        )
        _emit(payload, args.output)
        return 0

    src = Path(args.input)
    if src.is_dir():
        results = md.convert_directory(src, max_workers=args.workers)
        out_root = Path(args.output) if args.output else None
        for item in results:
            if item.result is None:
                print(f"warning: skipped {item.path}: {item.error}", file=sys.stderr)
                continue
            if out_root is not None:
                rel = Path(item.path).relative_to(src)
                target = (out_root / rel).with_suffix(".md")
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(item.result.text_content, encoding="utf-8")
            else:
                print(f"<!-- Source: {item.path} -->\n{item.result.text_content}\n")
        return 0

    res = md.convert_local(src)
    payload = (
        json.dumps(
            {"title": res.title, "format": res.format, "text_content": res.text_content},
            indent=2,
        )
        if args.json
        else res.text_content
    )
    _emit(payload, args.output)
    return 0


def _emit(text: str, output: str | None) -> None:
    if output:
        out_path = Path(output)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(text, encoding="utf-8")
    else:
        print(text)


if __name__ == "__main__":
    raise SystemExit(main())
