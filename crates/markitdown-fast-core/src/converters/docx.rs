use std::collections::HashMap;
use std::io::{Cursor, Read};

use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};
use zip::ZipArchive;

use crate::converters::pdf::{extract_first_heading, normalize_markdown};
use crate::converters::spreadsheet::{escape_md_cell, render_markdown_table};
use crate::error::{Error, Result};
use crate::{ConversionResult, ConvertOptions};

/// Convert Microsoft Word `.docx` bytes to Markdown (headings, formatting, lists, links, tables).
pub fn convert_docx(bytes: &[u8], _options: &ConvertOptions) -> Result<ConversionResult> {
    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor).map_err(|e| Error::ParseError {
        format: "docx",
        message: e.to_string(),
    })?;

    let rels = parse_relationships(&mut archive);
    let meta_title = parse_core_title(&mut archive);

    let mut xml = String::new();
    {
        let mut doc_file = archive
            .by_name("word/document.xml")
            .map_err(|e| Error::ParseError {
                format: "docx",
                message: format!("missing word/document.xml: {e}"),
            })?;
        doc_file.read_to_string(&mut xml)?;
    }

    let markdown = parse_document_xml(&xml, &rels)?;
    let cleaned = normalize_markdown(&markdown);
    let title = meta_title.or_else(|| extract_first_heading(&cleaned));

    Ok(ConversionResult {
        title,
        text_content: cleaned,
        format: "docx".to_string(),
    })
}

pub(crate) fn attr_val(e: &quick_xml::events::BytesStart<'_>, local: &str) -> Option<String> {
    for attr in e.attributes().flatten() {
        if attr.key.local_name().as_ref() == local {
            return attr
                .normalized_value(XmlVersion::default())
                .ok()
                .map(|v| v.into_owned());
        }
    }
    None
}

pub(crate) fn push_entity_ref(out: &mut String, r: &quick_xml::events::BytesRef<'_>) {
    if let Ok(Some(ch)) = r.resolve_char_ref() {
        out.push(ch);
        return;
    }
    let name = r.xml10_content();
    if let Some(resolved) = quick_xml::escape::resolve_predefined_entity(&name) {
        out.push_str(resolved);
    } else {
        out.push('&');
        out.push_str(&name);
        out.push(';');
    }
}

fn parse_relationships(archive: &mut ZipArchive<Cursor<&[u8]>>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut xml = String::new();
    if let Ok(mut file) = archive.by_name("word/_rels/document.xml.rels") {
        if file.read_to_string(&mut xml).is_ok() {
            let mut reader = Reader::from_str(&xml);
            let mut buf = Vec::new();
            loop {
                match reader.read_event_into(&mut buf) {
                    Ok(Event::Empty(ref e)) | Ok(Event::Start(ref e))
                        if e.local_name().as_ref() == "Relationship" =>
                    {
                        if let (Some(k), Some(v)) = (attr_val(e, "Id"), attr_val(e, "Target")) {
                            map.insert(k, v);
                        }
                    }
                    Ok(Event::Eof) | Err(_) => break,
                    _ => {}
                }
                buf.clear();
            }
        }
    }
    map
}

fn parse_core_title(archive: &mut ZipArchive<Cursor<&[u8]>>) -> Option<String> {
    let mut xml = String::new();
    let mut file = archive.by_name("docProps/core.xml").ok()?;
    file.read_to_string(&mut xml).ok()?;

    let mut reader = Reader::from_str(&xml);
    let mut buf = Vec::new();
    let mut in_title = false;
    let mut title = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) if e.local_name().as_ref() == "title" => {
                in_title = true;
            }
            Ok(Event::End(ref e)) if e.local_name().as_ref() == "title" => {
                break;
            }
            Ok(Event::Text(ref e)) if in_title => {
                title.push_str(&e.xml10_content());
            }
            Ok(Event::GeneralRef(ref r)) if in_title => {
                push_entity_ref(&mut title, r);
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    let trimmed = title.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

#[derive(Default)]
struct RunState {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    text: String,
}

#[derive(Default)]
struct ParagraphState {
    heading_level: Option<u8>,
    is_list_item: bool,
    list_level: usize,
    content: String,
}

fn parse_document_xml(xml: &str, rels: &HashMap<String, String>) -> Result<String> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut out = String::with_capacity(xml.len() / 4);

    let mut in_table = false;
    let mut table_rows: Vec<Vec<String>> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut in_cell = false;
    let mut cell_paragraphs: Vec<String> = Vec::new();

    let mut in_p = false;
    let mut para = ParagraphState::default();

    let mut in_r = false;
    let mut in_rpr = false;
    let mut run = RunState::default();

    let mut in_text = false;
    let mut hyperlink_url: Option<String> = None;
    let mut hyperlink_buf = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                "tbl" => {
                    in_table = true;
                    table_rows.clear();
                }
                "tr" if in_table => {
                    current_row.clear();
                }
                "tc" if in_table => {
                    in_cell = true;
                    cell_paragraphs.clear();
                }
                "p" => {
                    in_p = true;
                    para = ParagraphState::default();
                }
                "numPr" if in_p => {
                    para.is_list_item = true;
                }
                "hyperlink" if in_p => {
                    hyperlink_url = attr_val(e, "id").and_then(|id| rels.get(&id).cloned());
                    hyperlink_buf.clear();
                }
                "r" if in_p => {
                    in_r = true;
                    run = RunState::default();
                }
                "rPr" if in_r => {
                    in_rpr = true;
                }
                "t" | "delText" if in_r => {
                    in_text = true;
                }
                _ => {}
            },
            Ok(Event::Empty(ref e)) => match e.local_name().as_ref() {
                "pStyle" if in_p => {
                    if let Some(val) = attr_val(e, "val") {
                        para.heading_level = parse_heading_style(&val);
                        if val.to_ascii_lowercase().contains("list") {
                            para.is_list_item = true;
                        }
                    }
                }
                "ilvl" if in_p => {
                    if let Some(val) = attr_val(e, "val") {
                        para.list_level = val.parse::<usize>().unwrap_or(0);
                    }
                }
                "b" if in_rpr => {
                    run.bold = attr_val(e, "val")
                        .map(|v| v != "0" && v != "false")
                        .unwrap_or(true);
                }
                "i" if in_rpr => {
                    run.italic = attr_val(e, "val")
                        .map(|v| v != "0" && v != "false")
                        .unwrap_or(true);
                }
                "strike" if in_rpr => {
                    run.strike = attr_val(e, "val")
                        .map(|v| v != "0" && v != "false")
                        .unwrap_or(true);
                }
                "rFonts" if in_rpr => {
                    if let Some(font) = attr_val(e, "ascii").or_else(|| attr_val(e, "hAnsi")) {
                        let lf = font.to_ascii_lowercase();
                        if lf.contains("mono")
                            || lf.contains("courier")
                            || lf.contains("consolas")
                            || lf.contains("menlo")
                        {
                            run.code = true;
                        }
                    }
                }
                "br" if in_r => {
                    run.text.push('\n');
                }
                "tab" if in_r => {
                    run.text.push('\t');
                }
                _ => {}
            },
            Ok(Event::Text(ref e)) if in_text => {
                run.text.push_str(&e.xml10_content());
            }
            Ok(Event::GeneralRef(ref r)) if in_text => {
                push_entity_ref(&mut run.text, r);
            }
            Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                "t" | "delText" => {
                    in_text = false;
                }
                "rPr" => {
                    in_rpr = false;
                }
                "r" if in_r => {
                    in_r = false;
                    let formatted = format_run(&run);
                    if hyperlink_url.is_some() {
                        hyperlink_buf.push_str(&formatted);
                    } else {
                        para.content.push_str(&formatted);
                    }
                }
                "hyperlink" => {
                    if let Some(url) = hyperlink_url.take() {
                        let label = hyperlink_buf.trim();
                        if !label.is_empty() {
                            para.content.push('[');
                            para.content.push_str(label);
                            para.content.push_str("](");
                            para.content.push_str(&url);
                            para.content.push(')');
                        }
                    }
                    hyperlink_buf.clear();
                }
                "p" if in_p => {
                    in_p = false;
                    let trimmed = para.content.trim();
                    if in_cell {
                        if !trimmed.is_empty() {
                            cell_paragraphs.push(trimmed.to_string());
                        }
                    } else if !trimmed.is_empty() {
                        if let Some(lvl) = para.heading_level {
                            for _ in 0..lvl.clamp(1, 6) {
                                out.push('#');
                            }
                            out.push(' ');
                            out.push_str(trimmed);
                            out.push_str("\n\n");
                        } else if para.is_list_item {
                            for _ in 0..para.list_level {
                                out.push_str("  ");
                            }
                            out.push_str("- ");
                            out.push_str(trimmed);
                            out.push('\n');
                        } else {
                            out.push_str(trimmed);
                            out.push_str("\n\n");
                        }
                    }
                }
                "tc" if in_cell => {
                    in_cell = false;
                    current_row.push(escape_md_cell(&cell_paragraphs.join(" ")));
                }
                "tr" if in_table => {
                    if !current_row.is_empty() {
                        table_rows.push(std::mem::take(&mut current_row));
                    }
                }
                "tbl" if in_table => {
                    in_table = false;
                    if !table_rows.is_empty() {
                        out.push('\n');
                        render_markdown_table(&table_rows, &mut out);
                        out.push('\n');
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(Error::ParseError {
                    format: "docx",
                    message: e.to_string(),
                });
            }
            _ => {}
        }
        buf.clear();
    }

    Ok(out)
}

fn parse_heading_style(style: &str) -> Option<u8> {
    let lower = style.to_ascii_lowercase();
    if lower == "title" {
        return Some(1);
    }
    if lower == "subtitle" {
        return Some(2);
    }
    if let Some(rest) = lower.strip_prefix("heading") {
        let digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
        if let Ok(lvl) = digits.parse::<u8>() {
            return Some(lvl.clamp(1, 6));
        }
    }
    None
}

fn format_run(run: &RunState) -> String {
    if run.text.is_empty() {
        return String::new();
    }
    if run.text.trim().is_empty() {
        return run.text.clone();
    }

    let leading_ws = run.text.len() - run.text.trim_start().len();
    let trailing_ws = run.text.len() - run.text.trim_end().len();
    let lead = &run.text[..leading_ws];
    let trail = &run.text[run.text.len() - trailing_ws..];
    let core = &run.text[leading_ws..run.text.len() - trailing_ws];

    let mut inner = if run.code {
        format!("`{core}`")
    } else {
        core.to_string()
    };

    if run.strike {
        inner = format!("~~{inner}~~");
    }
    if run.bold && run.italic {
        inner = format!("***{inner}***");
    } else if run.bold {
        inner = format!("**{inner}**");
    } else if run.italic {
        inner = format!("*{inner}*");
    }

    format!("{lead}{inner}{trail}")
}
