use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use markitdown_fast_core::{ConvertOptions, MarkItDown};
use serde_json::{json, Value};

const PROTOCOL_VERSION: &str = "2024-11-05";

/// Minimal, zero-dependency MCP (Model Context Protocol) JSON-RPC 2.0 server over stdio.
pub fn run_mcp_server() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                writeln!(out, "{err}")?;
                out.flush()?;
                continue;
            }
        };

        // JSON-RPC notifications have no "id" and expect no response.
        let Some(id) = req.get("id").cloned() else {
            continue;
        };

        let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(Value::Null);

        let response = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": { "tools": {} },
                    "serverInfo": {
                        "name": "markitdown-fast",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            }),
            "ping" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {}
            }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "tools": [
                        {
                            "name": "convert_to_markdown",
                            "description": "Convert a local document (PDF, DOCX, PPTX, XLSX, XLS, ODS, HTML, EPUB, CSV, JSON, XML, ZIP) to clean LLM-ready Markdown.",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "uri": {
                                        "type": "string",
                                        "description": "Local file path or file:// URI to convert."
                                    },
                                    "include_frontmatter": {
                                        "type": "boolean",
                                        "description": "Prepend YAML frontmatter with title, format, and source.",
                                        "default": false
                                    }
                                },
                                "required": ["uri"]
                            }
                        },
                        {
                            "name": "convert_directory",
                            "description": "Convert all supported documents inside a directory in parallel using Rust.",
                            "inputSchema": {
                                "type": "object",
                                "properties": {
                                    "path": {
                                        "type": "string",
                                        "description": "Directory path to scan recursively."
                                    },
                                    "max_files": {
                                        "type": "integer",
                                        "description": "Maximum number of converted files to include in response.",
                                        "default": 25
                                    }
                                },
                                "required": ["path"]
                            }
                        }
                    ]
                }
            }),
            "tools/call" => handle_tool_call(id, &params),
            _ => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("Method not found: {method}") }
            }),
        };

        writeln!(out, "{response}")?;
        out.flush()?;
    }

    Ok(())
}

fn handle_tool_call(id: Value, params: &Value) -> Value {
    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    match name {
        "convert_to_markdown" => {
            let uri = match args.get("uri").and_then(|v| v.as_str()) {
                Some(u) => u,
                None => return tool_error(id, "missing required argument: uri"),
            };
            let include_frontmatter = args
                .get("include_frontmatter")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            let path = normalize_uri_to_path(uri);
            let md = MarkItDown::with_options(ConvertOptions {
                include_frontmatter,
            });
            match md.convert_path(&path) {
                Ok(res) => tool_ok(id, res.text_content),
                Err(e) => tool_error(id, &e.to_string()),
            }
        }
        "convert_directory" => {
            let dir = match args.get("path").and_then(|v| v.as_str()) {
                Some(p) => p,
                None => return tool_error(id, "missing required argument: path"),
            };
            let max_files = args.get("max_files").and_then(|v| v.as_u64()).unwrap_or(25) as usize;

            let md = MarkItDown::new();
            match md.convert_directory(dir, None) {
                Ok(results) => {
                    let mut combined = String::new();
                    for item in results.into_iter().take(max_files) {
                        if let Some(res) = item.result {
                            combined.push_str(&format!(
                                "# {}\n\n{}\n\n---\n\n",
                                item.path.display(),
                                res.text_content
                            ));
                        }
                    }
                    tool_ok(id, combined)
                }
                Err(e) => tool_error(id, &e.to_string()),
            }
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32602, "message": format!("Unknown tool: {name}") }
        }),
    }
}

fn normalize_uri_to_path(uri: &str) -> PathBuf {
    if let Some(stripped) = uri.strip_prefix("file://") {
        PathBuf::from(stripped)
    } else {
        PathBuf::from(uri)
    }
}

fn tool_ok(id: Value, text: String) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": {
            "content": [{ "type": "text", "text": text }],
            "isError": false
        }
    })
}

fn tool_error(id: Value, msg: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": {
            "content": [{ "type": "text", "text": msg }],
            "isError": true
        }
    })
}
