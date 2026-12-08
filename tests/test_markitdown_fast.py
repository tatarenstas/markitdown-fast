"""Comprehensive pytest suite for markitdown-fast."""

from __future__ import annotations

import io
import zipfile
from pathlib import Path

import docx
import openpyxl
import pytest
from fpdf import FPDF
from pptx import Presentation

from markitdown_fast import (
    DocumentConverterResult,
    MarkItDown,
    StreamInfo,
    convert,
    convert_batch,
    convert_directory,
)


def make_pdf(path: Path, pages: int = 2) -> Path:
    pdf = FPDF()
    pdf.set_auto_page_break(auto=True, margin=15)
    for i in range(1, pages + 1):
        pdf.add_page()
        pdf.set_font("Helvetica", "B", 16)
        pdf.cell(0, 10, f"Chapter {i}: Rust Performance", new_x="LMARGIN", new_y="NEXT")
        pdf.set_font("Helvetica", "", 11)
        pdf.multi_cell(
            0,
            6,
            f"Page {i} body text. MarkItDown Fast converts PDF documents directly in pure Rust.",
        )
    pdf.output(str(path))
    return path


def make_docx(path: Path) -> Path:
    doc = docx.Document()
    doc.core_properties.title = "Quarterly Report"
    doc.add_heading("Executive Summary", level=1)
    p = doc.add_paragraph("Revenue grew ")
    run = p.add_run("42%")
    run.bold = True
    p.add_run(" year over year.")
    doc.add_paragraph("First highlight", style="List Bullet")
    doc.add_paragraph("Second highlight", style="List Bullet")

    table = doc.add_table(rows=2, cols=2)
    table.cell(0, 0).text = "Metric"
    table.cell(0, 1).text = "Value"
    table.cell(1, 0).text = "ARR"
    table.cell(1, 1).text = "$12M"

    doc.save(str(path))
    return path


def make_pptx(path: Path) -> Path:
    prs = Presentation()
    layout = prs.slide_layouts[1]
    slide = prs.slides.add_slide(layout)
    slide.shapes.title.text = "Product Roadmap"
    body = slide.placeholders[1].text_frame
    body.text = "Launch v0.1 on PyPI"
    p2 = body.add_paragraph()
    p2.text = "Add built-in MCP server"
    p2.level = 1
    slide.notes_slide.notes_text_frame.text = "Remember to show the 50x benchmark chart."
    prs.save(str(path))
    return path


def make_xlsx(path: Path) -> Path:
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Sales"
    ws.append(["Region", "Units", "Revenue"])
    ws.append(["North", 120, 24000])
    ws.append(["South", 95, 19500])

    ws2 = wb.create_sheet("Summary")
    ws2.append(["Total", 215])
    wb.save(str(path))
    return path


def make_epub(path: Path) -> Path:
    with zipfile.ZipFile(path, "w") as zf:
        zf.writestr("mimetype", "application/epub+zip")
        zf.writestr(
            "META-INF/container.xml",
            """<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>""",
        )
        zf.writestr(
            "OEBPS/content.opf",
            """<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Rust Pocket Guide</dc:title>
  </metadata>
  <manifest>
    <item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine>
    <itemref idref="ch1"/>
  </spine>
</package>""",
        )
        zf.writestr(
            "OEBPS/ch1.xhtml",
            "<html><body><h2>Ownership</h2><p>Zero-cost abstractions.</p></body></html>",
        )
    return path


def test_pdf_conversion(tmp_path: Path) -> None:
    pdf_path = make_pdf(tmp_path / "sample.pdf")
    res = MarkItDown().convert(pdf_path)
    assert isinstance(res, DocumentConverterResult)
    assert res.format == "pdf"
    assert res.markdown == res.text_content
    assert "Rust Performance" in res.text_content
    assert "Page 2 body text" in res.text_content


def test_docx_conversion(tmp_path: Path) -> None:
    path = make_docx(tmp_path / "report.docx")
    res = MarkItDown().convert(path)
    assert res.format == "docx"
    assert res.title == "Quarterly Report"
    assert "# Executive Summary" in res.text_content
    assert "**42%**" in res.text_content
    assert "- First highlight" in res.text_content
    assert "| Metric | Value |" in res.text_content
    assert "| ARR | $12M |" in res.text_content


def test_pptx_conversion(tmp_path: Path) -> None:
    path = make_pptx(tmp_path / "deck.pptx")
    res = MarkItDown().convert(path)
    assert res.format == "pptx"
    assert res.title == "Product Roadmap"
    assert "<!-- Slide number: 1 -->" in res.text_content
    assert "# Product Roadmap" in res.text_content
    assert "Launch v0.1 on PyPI" in res.text_content
    assert "### Notes:" in res.text_content
    assert "50x benchmark chart" in res.text_content


def test_xlsx_conversion(tmp_path: Path) -> None:
    path = make_xlsx(tmp_path / "sales.xlsx")
    res = MarkItDown().convert(path)
    assert res.format == "xlsx"
    assert "## Sales" in res.text_content
    assert "| Region | Units | Revenue |" in res.text_content
    assert "| North | 120 | 24000 |" in res.text_content
    assert "## Summary" in res.text_content


def test_html_conversion_strips_scripts() -> None:
    html = b"""<!DOCTYPE html>
<html>
  <head><title>Hello &amp; Welcome</title><style>body { color: red; }</style></head>
  <body>
    <script>alert('xss')</script>
    <h1>Main Title</h1>
    <p>Visit <a href="https://example.com">Example</a> for <strong>details</strong>.</p>
  </body>
</html>"""
    res = MarkItDown().convert_stream(io.BytesIO(html), file_extension=".html")
    assert res.format == "html"
    assert res.title == "Hello & Welcome"
    assert "Main Title" in res.text_content
    assert "[Example](https://example.com)" in res.text_content
    assert "alert('xss')" not in res.text_content
    assert "color: red" not in res.text_content


def test_epub_conversion(tmp_path: Path) -> None:
    path = make_epub(tmp_path / "book.epub")
    res = convert(path)
    assert res.format == "epub"
    assert res.title == "Rust Pocket Guide"
    assert "Ownership" in res.text_content
    assert "Zero-cost abstractions." in res.text_content


def test_csv_tsv_json_xml() -> None:
    md = MarkItDown()

    csv_res = md.convert_stream(b"name,score\nAlice,99\nBob,87\n", file_extension=".csv")
    assert "| name | score |" in csv_res.text_content
    assert "| Alice | 99 |" in csv_res.text_content

    tsv_res = md.convert_stream(b"k\tv\na\t1\n", stream_info=StreamInfo(extension=".tsv"))
    assert "| k | v |" in tsv_res.text_content

    json_res = md.convert_stream(b'{"speed":"fast","x":50}', file_extension=".json")
    assert "```json" in json_res.text_content
    assert '"speed": "fast"' in json_res.text_content

    xml_res = md.convert_stream(b"<root><item>ok</item></root>", file_extension=".xml")
    assert "```xml" in xml_res.text_content


def test_zip_recursive_conversion(tmp_path: Path) -> None:
    zip_path = tmp_path / "bundle.zip"
    with zipfile.ZipFile(zip_path, "w") as zf:
        zf.writestr("notes.html", "<h1>Inner Page</h1><p>Inside zip.</p>")
        zf.writestr("data.csv", "col1,col2\n1,2\n")
        zf.writestr("__MACOSX/._notes.html", "junk")

    res = MarkItDown().convert(zip_path)
    assert res.format == "zip"
    assert "## File: notes.html" in res.text_content
    assert "Inner Page" in res.text_content
    assert "| col1 | col2 |" in res.text_content
    assert "__MACOSX" not in res.text_content


def test_magic_byte_detection_without_extension(tmp_path: Path) -> None:
    docx_bytes = make_docx(tmp_path / "hidden.docx").read_bytes()
    res = MarkItDown().convert_stream(docx_bytes)
    assert res.format == "docx"
    assert "Executive Summary" in res.text_content


def test_frontmatter_and_batch_and_directory(tmp_path: Path) -> None:
    p1 = make_docx(tmp_path / "a.docx")
    p2 = make_xlsx(tmp_path / "b.xlsx")
    p3 = tmp_path / "c.html"
    p3.write_text("<html><body><h1>Page C</h1></body></html>", encoding="utf-8")

    md = MarkItDown(include_frontmatter=True)
    single = md.convert(p1)
    assert single.text_content.startswith("---\n")
    assert "format: docx" in single.text_content

    batch = convert_batch([p1, p2, p3, tmp_path / "missing.pdf"])
    assert len(batch) == 4
    assert sum(1 for b in batch if b.ok) == 3
    assert batch[3].error is not None

    dir_results = convert_directory(tmp_path)
    assert len(dir_results) == 3
    assert all(r.ok for r in dir_results)


def test_missing_file_raises_file_not_found(tmp_path: Path) -> None:
    with pytest.raises(FileNotFoundError):
        MarkItDown().convert(tmp_path / "does_not_exist.pdf")
