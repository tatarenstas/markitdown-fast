use std::collections::HashMap;
use std::io::{Cursor, Read};

use quick_xml::events::Event;
use quick_xml::Reader;
use zip::ZipArchive;

use crate::converters::docx::{attr_val, push_entity_ref};
use crate::converters::html::convert_html;
use crate::converters::pdf::normalize_markdown;
use crate::error::{Error, Result};
use crate::{ConversionResult, ConvertOptions};

/// Convert EPUB e-book bytes to Markdown in OPF spine reading order.
pub fn convert_epub(bytes: &[u8], options: &ConvertOptions) -> Result<ConversionResult> {
    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor).map_err(|e| Error::ParseError {
        format: "epub",
        message: e.to_string(),
    })?;

    let opf_path = find_opf_path(&mut archive)?;
    let opf_dir = match opf_path.rfind('/') {
        Some(idx) => &opf_path[..=idx],
        None => "",
    };

    let mut opf_xml = String::new();
    {
        let mut opf_file = archive.by_name(&opf_path).map_err(|e| Error::ParseError {
            format: "epub",
            message: format!("missing OPF {opf_path}: {e}"),
        })?;
        opf_file.read_to_string(&mut opf_xml)?;
    }

    let (title, manifest, spine) = parse_opf(&opf_xml);

    let mut sections: Vec<String> = Vec::new();
    for idref in &spine {
        if let Some(href) = manifest.get(idref) {
            let full_path = format!("{opf_dir}{href}");
            if let Ok(mut chapter_file) = archive.by_name(&full_path) {
                let mut html_bytes = Vec::new();
                if chapter_file.read_to_end(&mut html_bytes).is_ok() {
                    if let Ok(res) = convert_html(&html_bytes, options) {
                        if !res.text_content.trim().is_empty() {
                            sections.push(res.text_content);
                        }
                    }
                }
            }
        }
    }

    let mut out = String::new();
    if let Some(ref t) = title {
        out.push_str("# ");
        out.push_str(t);
        out.push_str("\n\n");
    }
    out.push_str(&sections.join("\n\n---\n\n"));

    Ok(ConversionResult {
        title,
        text_content: normalize_markdown(&out),
        format: "epub".to_string(),
    })
}

fn find_opf_path(archive: &mut ZipArchive<Cursor<&[u8]>>) -> Result<String> {
    let mut xml = String::new();
    if let Ok(mut file) = archive.by_name("META-INF/container.xml") {
        file.read_to_string(&mut xml)?;
        let mut reader = Reader::from_str(&xml);
        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Empty(ref e)) | Ok(Event::Start(ref e))
                    if e.local_name().as_ref() == "rootfile" =>
                {
                    if let Some(path) = attr_val(e, "full-path") {
                        return Ok(path);
                    }
                }
                Ok(Event::Eof) | Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
    }

    for i in 0..archive.len() {
        if let Ok(f) = archive.by_index_raw(i) {
            if let Ok(name) = f.name() {
                if name.ends_with(".opf") {
                    return Ok(name.into_owned());
                }
            }
        }
    }

    Err(Error::ParseError {
        format: "epub",
        message: "no OPF package file found".to_string(),
    })
}

fn parse_opf(xml: &str) -> (Option<String>, HashMap<String, String>, Vec<String>) {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut title = None;
    let mut in_title = false;
    let mut title_buf = String::new();
    let mut manifest = HashMap::new();
    let mut spine = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                "title" => in_title = true,
                "item" => {
                    if let (Some(k), Some(v)) = (attr_val(e, "id"), attr_val(e, "href")) {
                        manifest.insert(k, v);
                    }
                }
                "itemref" => {
                    if let Some(v) = attr_val(e, "idref") {
                        spine.push(v);
                    }
                }
                _ => {}
            },
            Ok(Event::Empty(ref e)) => match e.local_name().as_ref() {
                "item" => {
                    if let (Some(k), Some(v)) = (attr_val(e, "id"), attr_val(e, "href")) {
                        manifest.insert(k, v);
                    }
                }
                "itemref" => {
                    if let Some(v) = attr_val(e, "idref") {
                        spine.push(v);
                    }
                }
                _ => {}
            },
            Ok(Event::Text(ref e)) if in_title => {
                title_buf.push_str(&e.xml10_content());
            }
            Ok(Event::GeneralRef(ref r)) if in_title => {
                push_entity_ref(&mut title_buf, r);
            }
            Ok(Event::End(ref e)) if e.local_name().as_ref() == "title" => {
                in_title = false;
                let t = title_buf.trim();
                if !t.is_empty() && title.is_none() {
                    title = Some(t.to_string());
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    (title, manifest, spine)
}
