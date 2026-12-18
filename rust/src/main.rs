//! fuwafuwapdf (Rust): a wkhtmltopdf-compatible command line on the Raikiri
//! layout engine, in one binary.
//!
//!     fuwafuwapdf [OPTIONS] <input.html|-> [more inputs...] <output.pdf|->
//!
//! Accepts the options KnpLabs/snappy (and so barryvdh/laravel-snappy) can
//! pass. Options with a CSS equivalent become an @page rule; the rest are
//! accepted and ignored, with a warning unless they are meaningless here.

mod options;
mod page_css;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use options::{Opts, UsageError};

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    match run(&argv) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("fuwafuwapdf: {e}");
            ExitCode::from(1)
        }
    }
}

fn run(argv: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let opts = options::parse(argv)?;
    if opts.flag("version") {
        println!("fuwafuwapdf {} (Raikiri)", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if opts.flag("help") || opts.positional.len() < 2 {
        if !opts.flag("help") {
            return Err(UsageError("needs an input and an output".into()).into());
        }
        println!("usage: fuwafuwapdf [OPTIONS] <input.html|-> [more inputs...] <output.pdf|->");
        return Ok(());
    }
    let quiet = opts.flag("quiet");
    let warn = |msg: &str| {
        if !quiet {
            eprintln!("fuwafuwapdf: warning: {msg}");
        }
    };
    for name in opts.unsupported() {
        warn(&format!("--{name} is not supported (ignored)"));
    }

    let (inputs, output) = opts.positional.split_at(opts.positional.len() - 1);
    if inputs.len() > 1 {
        warn("several inputs: only the first is converted for now");
    }
    let (source, base_dir) = read_input(&inputs[0])?;
    let title = opts.value("title").map(str::to_owned).or_else(|| title_of(&source));
    let css = page_css::build(&opts, title.as_deref().unwrap_or(""), &warn);
    let html = inject_head(&source, &format!("<style>{}{}</style>", page_css::DEFAULT_CSS, css));

    let mut builder = fulgur_core::config::Config::builder();
    if let Some(t) = &title {
        builder = builder.title(t.clone());
    }
    let mut config = builder.build();
    // wkhtmltopdf's defaults (A4, 10 mm), weaker than the document's @page.
    config.margin = fulgur_core::config::Margin::uniform_mm(10.0);
    config.producer = Some(format!("fuwafuwapdf {}", env!("CARGO_PKG_VERSION")));

    let pdf = fulgur_raikiri::render_html(&html, base_dir.as_deref(), &config)?;
    if output[0] == "-" {
        std::io::stdout().write_all(&pdf)?;
    } else {
        std::fs::write(&output[0], pdf)?;
    }
    Ok(())
}

fn read_input(src: &str) -> Result<(String, Option<PathBuf>), Box<dyn std::error::Error>> {
    if src == "-" {
        let mut data = Vec::new();
        std::io::stdin().read_to_end(&mut data)?;
        return Ok((decode(data), std::env::current_dir().ok()));
    }
    if src.starts_with("http://") || src.starts_with("https://") {
        return Err(UsageError(format!("{src}: URLs are not supported yet")).into());
    }
    let path = Path::new(src);
    let data = std::fs::read(path).map_err(|e| UsageError(format!("{src}: {e}")))?;
    let dir = path.parent().map(|p| if p.as_os_str().is_empty() { PathBuf::from(".") } else { p.to_path_buf() });
    Ok((decode(data), dir))
}

fn decode(mut data: Vec<u8>) -> String {
    if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        data.drain(..3);
    }
    String::from_utf8(data).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

fn find_ci(haystack: &str, needle: &str) -> Option<usize> {
    haystack.to_ascii_lowercase().find(needle)
}

/// Insert `extra` at the start of <head> (or create one), so the document's
/// own CSS comes later and wins.
fn inject_head(source: &str, extra: &str) -> String {
    for tag in ["<head", "<html"] {
        if let Some(start) = find_ci(source, tag) {
            if let Some(end) = source[start..].find('>') {
                let at = start + end + 1;
                let ins = if tag == "<head" { extra.to_owned() } else { format!("<head>{extra}</head>") };
                return format!("{}{}{}", &source[..at], ins, &source[at..]);
            }
        }
    }
    format!("{extra}{source}")
}

fn title_of(source: &str) -> Option<String> {
    let start = find_ci(source, "<title")?;
    let open = start + source[start..].find('>')? + 1;
    let close = open + find_ci(&source[open..], "</title")?;
    let t = source[open..close].trim();
    (!t.is_empty()).then(|| t.to_owned())
}

#[allow(dead_code)]
fn _assert_opts(_: &Opts) {}
