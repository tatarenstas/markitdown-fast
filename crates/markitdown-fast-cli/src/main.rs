mod mcp;

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use markitdown_fast_core::{ConvertOptions, MarkItDown};

#[derive(Parser, Debug)]
#[command(
    name = "markitdown-fast",
    version,
    about = "Blazing-fast pure-Rust drop-in replacement for Microsoft MarkItDown (CLI + MCP)."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Input file or directory path (omit to read from stdin).
    input: Option<PathBuf>,

    /// Output file path (or output directory when input is a directory).
    #[arg(short = 'o', long = "output")]
    output: Option<PathBuf>,

    /// File extension hint when reading from stdin (e.g. pdf, docx, html, xlsx).
    #[arg(short = 'x', long = "extension")]
    extension: Option<String>,

    /// MIME type hint when reading from stdin (e.g. application/pdf).
    #[arg(short = 'm', long = "mime-type")]
    mime_type: Option<String>,

    /// Prepend YAML frontmatter (title, format, source).
    #[arg(long = "frontmatter")]
    frontmatter: bool,

    /// Maximum parallel worker threads for directory conversion.
    #[arg(short = 'j', long = "workers")]
    workers: Option<usize>,

    /// Emit JSON output containing title, format, and text_content.
    #[arg(long = "json")]
    json: bool,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Start built-in Model Context Protocol (MCP) server over stdio.
    Mcp,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    if let Some(Commands::Mcp) = cli.command {
        return match mcp::run_mcp_server() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("MCP server error: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let md = MarkItDown::with_options(ConvertOptions {
        include_frontmatter: cli.frontmatter,
    });

    match cli.input {
        Some(path) if path.is_dir() => {
            run_directory(&md, &path, cli.output.as_deref(), cli.workers)
        }
        Some(path) => run_single_file(&md, &path, cli.output.as_deref(), cli.json),
        None => run_stdin(
            &md,
            cli.extension.as_deref(),
            cli.mime_type.as_deref(),
            cli.output.as_deref(),
            cli.json,
        ),
    }
}

fn run_single_file(md: &MarkItDown, path: &Path, output: Option<&Path>, as_json: bool) -> ExitCode {
    match md.convert_path(path) {
        Ok(res) => {
            let payload = if as_json {
                serde_json::to_string_pretty(&res).unwrap_or(res.text_content)
            } else {
                res.text_content
            };
            write_output(&payload, output)
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_stdin(
    md: &MarkItDown,
    ext: Option<&str>,
    mime: Option<&str>,
    output: Option<&Path>,
    as_json: bool,
) -> ExitCode {
    let mut buf = Vec::new();
    if let Err(e) = io::stdin().read_to_end(&mut buf) {
        eprintln!("error reading stdin: {e}");
        return ExitCode::FAILURE;
    }

    match md.convert_bytes(&buf, ext, mime) {
        Ok(res) => {
            let payload = if as_json {
                serde_json::to_string_pretty(&res).unwrap_or(res.text_content)
            } else {
                res.text_content
            };
            write_output(&payload, output)
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_directory(
    md: &MarkItDown,
    dir: &Path,
    out_dir: Option<&Path>,
    workers: Option<usize>,
) -> ExitCode {
    let results = match md.convert_directory(dir, workers) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut converted = 0usize;
    let mut failed = 0usize;

    for item in results {
        match item.result {
            Some(res) => {
                converted += 1;
                if let Some(target_root) = out_dir {
                    let rel = item.path.strip_prefix(dir).unwrap_or(&item.path);
                    let mut target = target_root.join(rel);
                    target.set_extension("md");
                    if let Some(parent) = target.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if let Err(e) = fs::write(&target, &res.text_content) {
                        eprintln!("error writing {}: {e}", target.display());
                        failed += 1;
                    }
                } else {
                    println!(
                        "<!-- Source: {} -->\n{}\n",
                        item.path.display(),
                        res.text_content
                    );
                }
            }
            None => {
                failed += 1;
                if let Some(err) = item.error {
                    eprintln!("warning: skipped {}: {err}", item.path.display());
                }
            }
        }
    }

    if out_dir.is_some() {
        eprintln!("Converted {converted} files ({failed} skipped/failed).");
    }

    if failed > 0 && converted == 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn write_output(content: &str, output: Option<&Path>) -> ExitCode {
    if let Some(path) = output {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        if let Err(e) = fs::write(path, content) {
            eprintln!("error writing {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    } else {
        let stdout = io::stdout();
        let mut handle = stdout.lock();
        if let Err(e) = writeln!(handle, "{content}") {
            eprintln!("error writing stdout: {e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
