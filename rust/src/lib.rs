//! Shared parts of the `fuwafuwapdf` and `fuwafuwapdf-image` commands.

pub mod charts;
pub mod legacy;
pub mod merge;
pub mod options;
pub mod page_css;
pub mod scale;

use std::io::Read;
use std::path::{Path, PathBuf};

use options::UsageError;

/// Raikiri configuration: wkhtmltopdf's defaults (A4, 10 mm), weaker than
/// the document's own @page.
pub fn config(title: Option<&str>) -> fulgur_core::config::Config {
    let mut builder = fulgur_core::config::Config::builder();
    if let Some(t) = title {
        builder = builder.title(t.to_owned());
    }
    let mut config = builder.build();
    config.margin = fulgur_core::config::Margin::uniform_mm(10.0);
    config.producer = Some(format!("fuwafuwapdf {}", env!("CARGO_PKG_VERSION")));
    config
}

/// The document with its ECharts charts drawn as inline SVG.
pub fn with_charts(source: String) -> Result<String, Box<dyn std::error::Error>> {
    if !charts::has_charts(&source) {
        return Ok(source);
    }
    let font = std::env::var("FUWAFUWAPDF_CHART_FONT").unwrap_or_else(|_| "sans-serif".into());
    Ok(charts::render_charts(&source, &font)?)
}

/// Print warnings unless --quiet.
pub fn warner(quiet: bool, prog: &'static str) -> impl Fn(&str) {
    move |msg: &str| {
        if !quiet {
            eprintln!("{prog}: warning: {msg}");
        }
    }
}

pub fn read_input(src: &str) -> Result<(String, Option<PathBuf>), Box<dyn std::error::Error>> {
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

pub fn decode(mut data: Vec<u8>) -> String {
    if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        data.drain(..3);
    }
    String::from_utf8(data).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

pub fn find_ci(haystack: &str, needle: &str) -> Option<usize> {
    haystack.to_ascii_lowercase().find(needle)
}

/// Insert `extra` at the start of <head> (or create one), so the document's
/// own CSS comes later and wins.
pub fn inject_head(source: &str, extra: &str) -> String {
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

pub fn title_of(source: &str) -> Option<String> {
    let start = find_ci(source, "<title")?;
    let open = start + source[start..].find('>')? + 1;
    let close = open + find_ci(&source[open..], "</title")?;
    let t = source[open..close].trim();
    (!t.is_empty()).then(|| t.to_owned())
}

