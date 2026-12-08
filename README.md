# markitdown-fast

[![CI](https://github.com/tatarenstas/markitdown-fast/actions/workflows/ci.yml/badge.svg)](https://github.com/tatarenstas/markitdown-fast/actions/workflows/ci.yml)
[![PyPI](https://img.shields.io/pypi/v/markitdown-fast)](https://pypi.org/project/markitdown-fast/)
[![Python Versions](https://img.shields.io/pypi/pyversions/markitdown-fast)](https://pypi.org/project/markitdown-fast/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

**Blazing-fast, pure-Rust drop-in replacement for [Microsoft MarkItDown](https://github.com/microsoft/markitdown).**

Convert PDF, DOCX, PPTX, XLSX, XLS, ODS, HTML, EPUB, CSV, TSV, JSON, XML, YAML, and ZIP archives into clean, LLM-ready Markdown — **50x–960x faster**, with **zero Python runtime dependencies**, native multi-core batch processing, a single-binary CLI, and a built-in **MCP server**.

<p align="center">
  <img src="assets/benchmark.svg" alt="markitdown-fast vs microsoft/markitdown benchmark chart" width="100%">
</p>

---

## Why `markitdown-fast`?

| Feature | `microsoft/markitdown` | `markitdown-fast` |
| --- | --- | --- |
| Core Engine | Pure Python (`pdfminer`, `mammoth`, `openpyxl`, `bs4`, `onnxruntime`) | **Pure Rust** (`pdf_oxide`, `calamine`, `quick-xml`, `htmd`, `rayon`) |
| Python Dependencies | 50+ packages (~300 MB+) | **0 Python dependencies** (single native wheel) |
| Parallel Batching | Sequential (GIL-bound) | **GIL-free multi-core (`convert_batch` / Rayon)** |
| Free-Threaded Python (no-GIL) | Limited | **Native (`gil_used = false`)** |
| CLI Startup | Slow Python + ONNX cold start | **Instant single binary** |
| MCP Server | Separate Node/Python wrapper | **Built-in (`markitdown-fast mcp`)** |

---

## Benchmarks

Measured on Apple Silicon (`Darwin arm64`, Python 3.12.14) using the reproducible script in [`benchmarks/bench_vs_markitdown.py`](benchmarks/bench_vs_markitdown.py).

### Single-File Conversion (median of 5 runs)

| Document | `microsoft/markitdown` | `markitdown-fast` | Speedup |
| --- | ---: | ---: | ---: |
| PDF (10 pages) | 1,191.7 ms | 19.37 ms | **61.5x** |
| DOCX (15 sections + tables) | 418.8 ms | 0.43 ms | **967.8x** |
| PPTX (20 slides + notes) | 70.1 ms | 0.63 ms | **112.1x** |
| XLSX (1,100 rows, 2 sheets) | 474.3 ms | 4.43 ms | **107.2x** |
| HTML (150 KB, 80 sections) | 39.5 ms | 0.73 ms | **53.9x** |
| CSV (2,000 rows) | 11.9 ms | 1.14 ms | **10.5x** |
| ZIP (mixed bundle) | 879.7 ms | 6.84 ms | **128.5x** |

### Batch Corpus (60 mixed files: PDF, DOCX, PPTX, XLSX, HTML, CSV)

| Mode | Total Time | Throughput | Speedup |
| --- | ---: | ---: | ---: |
| `microsoft/markitdown` (sequential) | 9.20 s | 6.5 files/s | 1.0x |
| `markitdown-fast` (sequential) | 0.151 s | 398.3 files/s | **61.0x** |
| `markitdown-fast` (`convert_batch`, Rayon) | **0.062 s** | **969.1 files/s** | **148.5x** |

Reproduce on your own machine:

```bash
python benchmarks/bench_vs_markitdown.py
```

### Why is it up to 967x faster on DOCX?

In `microsoft/markitdown`, converting a `.docx` runs four heavy Python stages in sequence:
1. **Magika (ONNX Runtime)** neural file-type detection,
2. **`mammoth`** (builds a full Python DOM from OOXML and renders intermediate HTML),
3. **`BeautifulSoup4`** (re-parses that HTML into a *second* Python DOM tree),
4. **`markdownify`** (walks the DOM in pure Python with regexes).

`markitdown-fast` skips the intermediate HTML and DOM entirely: it sniffs magic bytes in nanoseconds, decompresses `word/document.xml` in native Rust (`zlib-rs`), and streams directly to Markdown in a single linear pass with `quick-xml`.

---

## Installation

### Python (`pip` / `uv`)

```bash
pip install markitdown-fast
# or
uv add markitdown-fast
```

### Rust CLI (`cargo`)

```bash
cargo install markitdown-fast-cli
```

---

## Quick Start (Python — Drop-In API)

Swap a single import to speed up existing `markitdown` code:

```python
# Before:
# from markitdown import MarkItDown

# After:
from markitdown_fast import MarkItDown

md = MarkItDown()

# 1. Convert a local file
result = md.convert("report.pdf")
print(result.text_content)  # or result.markdown

# 2. Convert a binary stream or bytes (auto-detects format via magic bytes!)
with open("presentation.pptx", "rb") as f:
    result = md.convert_stream(f)
    print(result.markdown)

# 3. Parallel batch conversion across all CPU cores (releases the GIL!)
results = md.convert_batch(["a.pdf", "b.docx", "c.xlsx", "d.html"])
for item in results:
    if item.ok:
        print(item.path, len(item.result.markdown))

# 4. Recursively convert an entire folder in parallel
docs = md.convert_directory("./knowledge_base", max_workers=8)
```

Optional YAML frontmatter (`title`, `format`, `source`) for RAG pipelines:

```python
md = MarkItDown(include_frontmatter=True)
print(md.convert("spec.docx").markdown)
```

---

## CLI Usage

```bash
# Convert a single file to stdout
markitdown-fast document.pdf

# Save output to a file
markitdown-fast spreadsheet.xlsx -o output.md

# Pipe from stdin (auto-detects PDF/DOCX/XLSX/HTML/JSON via magic bytes)
cat report.pdf | markitdown-fast > report.md

# Convert an entire directory recursively in parallel
markitdown-fast ./docs -o ./markdown_out --workers 8

# Emit structured JSON (title, format, text_content)
markitdown-fast --json deck.pptx
```

---

## Built-in MCP Server (for AI Agents)

`markitdown-fast` ships with a zero-dependency **Model Context Protocol (MCP)** server over stdio (`convert_to_markdown` and `convert_directory` tools).

Add it to Claude Desktop, Cursor, Claude Code, or any MCP client:

```json
{
  "mcpServers": {
    "markitdown-fast": {
      "command": "markitdown-fast",
      "args": ["mcp"]
    }
  }
}
```

---

## Supported Formats

| Category | Formats | Notes |
| --- | --- | --- |
| **Documents** | PDF (`.pdf`), Word (`.docx`), PowerPoint (`.pptx`), EPUB (`.epub`) | Layout-aware PDF, headings, bold/italic/code, links, lists, tables, slide order & speaker notes |
| **Spreadsheets** | Excel (`.xlsx`, `.xlsm`, `.xls`, `.xlsb`), OpenDocument (`.ods`) | Multi-sheet GFM Markdown tables via `calamine` |
| **Web & Data** | HTML (`.html`, `.htm`), CSV (`.csv`), TSV (`.tsv`), JSON, XML, YAML | Strips `<script>`/`<style>`/`<svg>`, extracts `<title>` |
| **Archives** | ZIP (`.zip`) | Recursive conversion with zip-bomb depth & size limits |
| **Text** | Markdown (`.md`), Plain text (`.txt`, logs, source files) | Pass-through & title extraction |

Format detection supports extension hints, MIME types, and **magic-byte sniffing** (including inspecting OOXML / EPUB / ODS containers without extensions).

### Current Scope & Roadmap

`markitdown-fast` focuses on fast, local, deterministic document extraction for RAG and agent pipelines. Compared to `markitdown[all]`, the following multimodal/network features are **not yet included** (planned for upcoming releases):
- OCR for image-only / scanned PDFs and image captioning via external Vision LLMs
- Audio transcription (`.mp3` / `.wav`) and YouTube transcript fetching
- Remote URL fetching directly inside `convert("https://...")`

---

## Architecture

```text
markitdown-fast/
├── crates/
│   ├── markitdown-fast-core/   # Pure-Rust conversion engine & Rayon batching
│   ├── markitdown-fast-cli/    # Standalone CLI binary + built-in MCP server
│   └── markitdown-fast-py/     # PyO3 native Python extension (no-GIL ready)
├── python/markitdown_fast/     # Drop-in Python API + .pyi type stubs
├── tests/                      # End-to-end pytest suite
└── benchmarks/                 # Reproducible benchmark vs microsoft/markitdown
```

---

## Development

```bash
# Create Python environment & install dev dependencies
uv venv --python 3.12 .venv
uv pip install --python .venv/bin/python maturin pytest python-docx python-pptx openpyxl fpdf2

# Build native Python extension (release mode)
VIRTUAL_ENV=$PWD/.venv .venv/bin/maturin develop --release

# Run Rust & Python tests
cargo test -p markitdown-fast-core -p markitdown-fast-cli
.venv/bin/pytest -v
```

## License

MIT
