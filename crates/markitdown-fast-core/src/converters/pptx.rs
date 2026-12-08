use std::io::{Cursor, Read};

use quick_xml::events::Event;
use quick_xml::Reader;
use zip::ZipArchive;

use crate::converters::docx::{attr_val, push_entity_ref};
use crate::converters::pdf::normalize_markdown;
use crate::converters::spreadsheet::{escape_md_cell, render_markdown_table};
use crate::error::{Error, Result};
use crate::{ConversionResult, ConvertOptions};

/// Convert Microsoft PowerPoint `.pptx` bytes to Markdown (slides in order, titles, bullets, tables, notes).
pub fn convert_pptx(bytes: &[u8], _options: &ConvertOptions) -> Result<ConversionResult> {
    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor).map_err(|e| Error::ParseError {
        format: "pptx",
        message: e.to_string(),
    })?;

    let mut slide_entries: Vec<(u32, String)> = Vec::new();
    for i in 0..archive.len() {
        if let Ok(file) = archive.by_index_raw(i) {
            if let Ok(raw_name) = file.name() {
                let name = raw_name.into_owned();
                if let Some(num) = extract_slide_number(&name, "ppt/slides/slide", ".xml") {
                    slide_entries.push((num, name));
                }
            }
        }
    }
    slide_entries.sort_by_key(|(num, _)| *num);

    let mut out = String::with_capacity(bytes.len().min(64 * 1024));
    let mut first_title: Option<String> = None;

    for (slide_num, slide_path) in &slide_entries {
        let mut xml = String::new();
        if let Ok(mut file) = archive.by_name(slide_path) {
            file.read_to_string(&mut xml)?;
        }

        let (slide_title, body) = parse_slide_xml(&xml)?;
        if first_title.is_none() {
            first_title = slide_title.clone();
        }

        out.push_str(&format!("<!-- Slide number: {slide_num} -->\n"));
        if let Some(t) = slide_title {
            out.push_str("# ");
            out.push_str(&t);
            out.push_str("\n\n");
        }
        if !body.is_empty() {
            out.push_str(&body);
            out.push('\n');
        }

        let notes_path = format!("ppt/notesSlides/notesSlide{slide_num}.xml");
        if let Ok(mut notes_file) = archive.by_name(&notes_path) {
            let mut notes_xml = String::new();
            if notes_file.read_to_string(&mut notes_xml).is_ok() {
                let notes = extract_notes_text(&notes_xml);
                if !notes.is_empty() {
                    out.push_str("\n### Notes:\n");
                    out.push_str(&notes);
                    out.push('\n');
                }
            }
        }

        out.push('\n');
    }

    Ok(ConversionResult {
        title: first_title,
        text_content: normalize_markdown(&out),
        format: "pptx".to_string(),
    })
}

fn extract_slide_number(name: &str, prefix: &str, suffix: &str) -> Option<u32> {
    let rest = name.strip_prefix(prefix)?.strip_suffix(suffix)?;
    rest.parse::<u32>().ok()
}

fn parse_slide_xml(xml: &str) -> Result<(Option<String>, String)> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();

    let mut slide_title: Option<String> = None;
    let mut out = String::new();

    let mut in_sp = false;
    let mut sp_is_title = false;
    let mut sp_paragraphs: Vec<(usize, String)> = Vec::new();

    let mut in_tbl = false;
    let mut table_rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut in_tc = false;
    let mut cell_texts: Vec<String> = Vec::new();

    let mut in_p = false;
    let mut p_level = 0usize;
    let mut p_text = String::new();
    let mut in_t = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                "sp" => {
                    in_sp = true;
                    sp_is_title = false;
                    sp_paragraphs.clear();
                }
                "tbl" => {
                    in_tbl = true;
                    table_rows.clear();
                }
                "tr" if in_tbl => {
                    current_row.clear();
                }
                "tc" if in_tbl => {
                    in_tc = true;
                    cell_texts.clear();
                }
                "p" if in_sp || in_tc => {
                    in_p = true;
                    p_level = 0;
                    p_text.clear();
                }
                "t" if in_p => {
                    in_t = true;
                }
                _ => {}
            },
            Ok(Event::Empty(ref e)) => match e.local_name().as_ref() {
                "ph" if in_sp => {
                    if let Some(v) = attr_val(e, "type") {
                        if v == "title" || v == "ctrTitle" {
                            sp_is_title = true;
                        }
                    }
                }
                "pPr" if in_p => {
                    if let Some(v) = attr_val(e, "lvl") {
                        p_level = v.parse::<usize>().unwrap_or(0);
                    }
                }
                "br" if in_p => {
                    p_text.push('\n');
                }
                _ => {}
            },
            Ok(Event::Text(ref e)) if in_t => {
                p_text.push_str(&e.xml10_content());
            }
            Ok(Event::GeneralRef(ref r)) if in_t => {
                push_entity_ref(&mut p_text, r);
            }
            Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                "t" => {
                    in_t = false;
                }
                "p" if in_p => {
                    in_p = false;
                    let trimmed = p_text.trim();
                    if !trimmed.is_empty() {
                        if in_tc {
                            cell_texts.push(trimmed.to_string());
                        } else if in_sp {
                            sp_paragraphs.push((p_level, trimmed.to_string()));
                        }
                    }
                }
                "sp" if in_sp => {
                    in_sp = false;
                    if sp_is_title && slide_title.is_none() && !sp_paragraphs.is_empty() {
                        let joined: Vec<&str> =
                            sp_paragraphs.iter().map(|(_, s)| s.as_str()).collect();
                        slide_title = Some(joined.join(" "));
                    } else {
                        for (lvl, text) in &sp_paragraphs {
                            if *lvl > 0 {
                                for _ in 0..(*lvl - 1) {
                                    out.push_str("  ");
                                }
                                out.push_str("- ");
                            }
                            out.push_str(text);
                            out.push('\n');
                        }
                        if !sp_paragraphs.is_empty() {
                            out.push('\n');
                        }
                    }
                }
                "tc" if in_tc => {
                    in_tc = false;
                    current_row.push(escape_md_cell(&cell_texts.join(" ")));
                }
                "tr" if in_tbl => {
                    if !current_row.is_empty() {
                        table_rows.push(std::mem::take(&mut current_row));
                    }
                }
                "tbl" if in_tbl => {
                    in_tbl = false;
                    if !table_rows.is_empty() {
                        render_markdown_table(&table_rows, &mut out);
                        out.push('\n');
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(Error::ParseError {
                    format: "pptx",
                    message: e.to_string(),
                });
            }
            _ => {}
        }
        buf.clear();
    }

    Ok((slide_title, out))
}

fn extract_notes_text(xml: &str) -> String {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut out = String::new();
    let mut in_body_sp = false;
    let mut in_p = false;
    let mut in_t = false;
    let mut para = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Empty(ref e)) if e.local_name().as_ref() == "ph" => {
                if attr_val(e, "type").as_deref() == Some("body") {
                    in_body_sp = true;
                }
            }
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                "p" if in_body_sp => {
                    in_p = true;
                    para.clear();
                }
                "t" if in_p => {
                    in_t = true;
                }
                _ => {}
            },
            Ok(Event::Text(ref e)) if in_t => {
                para.push_str(&e.xml10_content());
            }
            Ok(Event::GeneralRef(ref r)) if in_t => {
                push_entity_ref(&mut para, r);
            }
            Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                "t" => in_t = false,
                "p" if in_p => {
                    in_p = false;
                    let trimmed = para.trim();
                    if !trimmed.is_empty() {
                        out.push_str(trimmed);
                        out.push('\n');
                    }
                }
                "sp" => in_body_sp = false,
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    out.trim().to_string()
}
