"""Reproducible benchmark: markitdown-fast (Rust) vs microsoft/markitdown (Python).

Run:
    .venv/bin/python benchmarks/bench_vs_markitdown.py
"""

from __future__ import annotations

import platform
import shutil
import statistics
import tempfile
import time
import zipfile
from pathlib import Path

import docx
import openpyxl
from fpdf import FPDF
from markitdown import MarkItDown as PyMarkItDown
from pptx import Presentation

from markitdown_fast import MarkItDown as FastMarkItDown


def build_fixtures(root: Path) -> dict[str, Path]:
    files: dict[str, Path] = {}

    # 1. 10-page PDF
    pdf_path = root / "report_10p.pdf"
    pdf = FPDF()
    pdf.set_auto_page_break(auto=True, margin=15)
    for p in range(1, 11):
        pdf.add_page()
        pdf.set_font("Helvetica", "B", 15)
        pdf.cell(0, 10, f"Section {p}: Benchmark Analysis", new_x="LMARGIN", new_y="NEXT")
        pdf.set_font("Helvetica", "", 10)
        for para in range(12):
            pdf.set_x(pdf.l_margin)
            pdf.multi_cell(
                0,
                5,
                f"Paragraph {p}.{para}: High-throughput document ingestion is critical for modern "
                "retrieval-augmented generation (RAG) and enterprise AI agent pipelines. "
                "Pure Rust eliminates interpreter overhead and enables true multi-core parallelism.",
                new_x="LMARGIN",
                new_y="NEXT",
            )
    pdf.output(str(pdf_path))
    files["PDF (10 pages)"] = pdf_path

    # 2. Rich DOCX with headings, paragraphs, bullets, and tables
    docx_path = root / "spec.docx"
    doc = docx.Document()
    doc.core_properties.title = "Engineering Specification"
    for s in range(1, 16):
        doc.add_heading(f"Module {s}: Architecture Overview", level=1)
        for para in range(5):
            p = doc.add_paragraph("Component latency target is ")
            r = p.add_run(f"{s * 2 + para}ms")
            r.bold = True
            p.add_run(" under p99 production load with streaming backpressure enabled.")
        for b in range(4):
            doc.add_paragraph(f"Requirement {s}.{b}: Zero-copy buffer handling.", style="List Bullet")
        tbl = doc.add_table(rows=6, cols=4)
        headers = ["Field", "Type", "Nullable", "Description"]
        for c, h in enumerate(headers):
            tbl.cell(0, c).text = h
        for row_i in range(1, 6):
            tbl.cell(row_i, 0).text = f"col_{row_i}"
            tbl.cell(row_i, 1).text = "string"
            tbl.cell(row_i, 2).text = "false"
            tbl.cell(row_i, 3).text = f"Sample column {row_i} for section {s}"
    doc.save(str(docx_path))
    files["DOCX (15 sections + tables)"] = docx_path

    # 3. 20-slide PPTX with bullets and speaker notes
    pptx_path = root / "deck_20slides.pptx"
    prs = Presentation()
    for s in range(1, 21):
        slide = prs.slides.add_slide(prs.slide_layouts[1])
        slide.shapes.title.text = f"Slide {s}: Performance Milestone"
        tf = slide.placeholders[1].text_frame
        tf.text = f"Primary takeaway for slide {s}"
        for b in range(5):
            p = tf.add_paragraph()
            p.text = f"Supporting metric #{b + 1}: throughput improved by {(b + 1) * 15}x"
            p.level = 1
        slide.notes_slide.notes_text_frame.text = f"Speaker notes for slide {s}."
    prs.save(str(pptx_path))
    files["PPTX (20 slides + notes)"] = pptx_path

    # 4. Multi-sheet XLSX (1,000 rows x 8 cols)
    xlsx_path = root / "metrics_1000r.xlsx"
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = "Metrics"
    ws.append(["id", "region", "service", "p50_ms", "p95_ms", "p99_ms", "rps", "status"])
    for r in range(1, 1001):
        ws.append([r, "us-east-1", f"svc-{r % 20}", 1.2 + (r % 5), 4.8, 11.4, 5000 + r, "healthy"])
    ws2 = wb.create_sheet("Summary")
    ws2.append(["metric", "value"])
    for r in range(1, 101):
        ws2.append([f"kpi_{r}", r * 3.14])
    wb.save(str(xlsx_path))
    files["XLSX (1,100 rows, 2 sheets)"] = xlsx_path

    # 5. Large HTML page (~150 KB)
    html_path = root / "article.html"
    sections = []
    for i in range(1, 80):
        sections.append(
            f"<section><h2>Section {i}</h2>"
            f"<p>Detailed technical discussion about <strong>Rust</strong> and "
            f"<a href='https://example.com/{i}'>Python interoperability</a>.</p>"
            f"<ul><li>Item A-{i}</li><li>Item B-{i}</li><li>Item C-{i}</li></ul>"
            f"<table><tr><th>Key</th><th>Val</th></tr><tr><td>k{i}</td><td>v{i}</td></tr></table>"
            "</section>"
        )
    html_path.write_text(
        "<!DOCTYPE html><html><head><title>Large Article</title>"
        "<style>.x{display:none}</style><script>console.log('skip')</script></head>"
        f"<body><h1>Benchmark Article</h1>{''.join(sections)}</body></html>",
        encoding="utf-8",
    )
    files["HTML (150 KB, 80 sections)"] = html_path

    # 6. CSV (2,000 rows)
    csv_path = root / "events_2000r.csv"
    lines = ["event_id,user_id,action,latency_ms,region"]
    for i in range(1, 2001):
        lines.append(f"evt_{i},usr_{i % 500},convert,{0.42 + (i % 7)},eu-central-1")
    csv_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    files["CSV (2,000 rows)"] = csv_path

    # 7. Mixed ZIP archive
    zip_path = root / "archive.zip"
    with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.write(docx_path, arcname="docs/spec.docx")
        zf.write(xlsx_path, arcname="data/metrics.xlsx")
        zf.write(html_path, arcname="web/article.html")
        zf.write(csv_path, arcname="data/events.csv")
    files["ZIP (mixed bundle)"] = zip_path

    return files


def time_median(fn, repeats: int = 5) -> float:
    # Warmup
    fn()
    times = []
    for _ in range(repeats):
        t0 = time.perf_counter()
        fn()
        times.append(time.perf_counter() - t0)
    return statistics.median(times)


def main() -> None:
    tmp = Path(tempfile.mkdtemp(prefix="markitdown_fast_bench_"))
    try:
        files = build_fixtures(tmp)

        py_md = PyMarkItDown()
        fast_md = FastMarkItDown()

        print(f"Machine: {platform.system()} {platform.machine()} | Python {platform.python_version()}")
        print("\n### Single-File Benchmark (median of 5 runs)\n")
        print("| Document | microsoft/markitdown | markitdown-fast | Speedup |")
        print("| --- | ---: | ---: | ---: |")

        for label, path in files.items():
            py_sec = time_median(lambda p=path: py_md.convert(str(p)), repeats=5)
            rs_sec = time_median(lambda p=path: fast_md.convert(str(p)), repeats=5)
            speedup = py_sec / rs_sec if rs_sec > 0 else float("inf")
            print(
                f"| {label} | {py_sec * 1000:.1f} ms | {rs_sec * 1000:.2f} ms | **{speedup:.1f}x** |"
            )

        # Batch corpus: 60 mixed files (10 copies of each of the 6 core formats)
        batch_dir = tmp / "batch_corpus"
        batch_dir.mkdir()
        batch_paths: list[Path] = []
        core_keys = [k for k in files if not k.startswith("ZIP")]
        for copy_i in range(10):
            for idx, key in enumerate(core_keys):
                src = files[key]
                dst = batch_dir / f"doc_{copy_i:02d}_{idx}{src.suffix}"
                shutil.copy2(src, dst)
                batch_paths.append(dst)

        print(f"\n### Batch Corpus Benchmark ({len(batch_paths)} mixed files: PDF/DOCX/PPTX/XLSX/HTML/CSV)\n")
        t0 = time.perf_counter()
        for p in batch_paths:
            py_md.convert(str(p))
        py_batch = time.perf_counter() - t0

        t0 = time.perf_counter()
        for p in batch_paths:
            fast_md.convert(str(p))
        rs_seq = time.perf_counter() - t0

        t0 = time.perf_counter()
        res = fast_md.convert_batch(batch_paths)
        rs_par = time.perf_counter() - t0
        assert all(r.ok for r in res)

        print("| Mode | Total Time | Throughput | Speedup vs markitdown |")
        print("| --- | ---: | ---: | ---: |")
        print(f"| microsoft/markitdown (sequential) | {py_batch:.2f} s | {len(batch_paths) / py_batch:.1f} files/s | 1.0x |")
        print(
            f"| markitdown-fast (sequential) | {rs_seq:.3f} s | {len(batch_paths) / rs_seq:.1f} files/s | **{py_batch / rs_seq:.1f}x** |"
        )
        print(
            f"| markitdown-fast (`convert_batch`, Rayon) | {rs_par:.3f} s | {len(batch_paths) / rs_par:.1f} files/s | **{py_batch / rs_par:.1f}x** |"
        )
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    main()
