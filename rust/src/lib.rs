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

/// Where a document's relative references resolve.
pub enum Base {
    /// A local directory (or none: `about:blank`).
    Dir(Option<PathBuf>),
    /// The URL the document came from.
    Url(fulgur_raikiri::Url),
}

/// Lay out and paint `html` with its references resolving against `base`,
/// with `user_css` (`--user-style-sheet`) as a user stylesheet: under every
/// rule of the document, unless `!important`.
pub fn render(
    html: &str,
    base: &Base,
    config: &fulgur_core::config::Config,
    user_css: Option<&str>,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut bundle = fulgur_core::AssetBundle::default();
    if let Some(css) = user_css {
        bundle.add_css(css);
    }
    let options = fulgur_raikiri::RenderOptions {
        assets: user_css.map(|_| &bundle),
        ..Default::default()
    };
    Ok(match base {
        Base::Dir(dir) => fulgur_raikiri::render_html_with_options(html, dir.as_deref(), config, &options)?,
        Base::Url(url) => fulgur_raikiri::render_html_at_url(html, url, config, &options)?,
    })
}

/// The `--user-style-sheet` file (a path or an http(s) URL), as text.
pub fn user_style_sheet(src: Option<&str>) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let Some(src) = src else { return Ok(None) };
    let (text, _) = read_input(src).map_err(|e| UsageError(format!("--user-style-sheet: {e}")))?;
    Ok(Some(text))
}

pub fn read_input(src: &str) -> Result<(String, Base), Box<dyn std::error::Error>> {
    if src == "-" {
        let mut data = Vec::new();
        std::io::stdin().read_to_end(&mut data)?;
        return Ok((decode(data), Base::Dir(std::env::current_dir().ok())));
    }
    if src.starts_with("http://") || src.starts_with("https://") {
        let mut url = fulgur_raikiri::Url::parse(src).map_err(|e| UsageError(format!("{src}: {e}")))?;
        // Follow redirects here: the document's URL is where it ends up.
        for _ in 0..10 {
            match fulgur_raikiri::web::get(&url).map_err(|e| UsageError(format!("{src}: {e}")))? {
                fulgur_raikiri::web::Response::Redirect { location, .. } => url = location,
                fulgur_raikiri::web::Response::Body { bytes, content_type, url } => {
                    return Ok((decode_with_charset(bytes, content_type.as_deref()), Base::Url(url)));
                }
            }
        }
        return Err(UsageError(format!("{src}: too many redirects")).into());
    }
    let path = Path::new(src);
    let data = std::fs::read(path).map_err(|e| UsageError(format!("{src}: {e}")))?;
    let dir = path.parent().map(|p| if p.as_os_str().is_empty() { PathBuf::from(".") } else { p.to_path_buf() });
    Ok((decode(data), Base::Dir(dir)))
}

/// A fetched page as text: in the charset its `Content-Type` names, or else
/// the one a `<meta>` in its first 1024 bytes names, or else UTF-8.
pub fn decode_with_charset(data: Vec<u8>, content_type: Option<&str>) -> String {
    let label = content_type
        .and_then(|t| charset_in(t))
        .or_else(|| {
            let head = String::from_utf8_lossy(&data[..data.len().min(1024)]).to_ascii_lowercase();
            charset_in(&head)
        });
    match label.and_then(|l| encoding_rs::Encoding::for_label(l.as_bytes())) {
        Some(enc) if enc != encoding_rs::UTF_8 => enc.decode(&data).0.into_owned(),
        _ => decode(data),
    }
}

/// The value of the first `charset=` in `text`.
fn charset_in(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let at = lower.find("charset=")? + 8;
    let value: String = lower[at..]
        .trim_start_matches(['"', '\''])
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
        .collect();
    (!value.is_empty()).then_some(value)
}

pub fn decode(mut data: Vec<u8>) -> String {
    if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        data.drain(..3);
    }
    String::from_utf8(data).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn charsets() {
        let sjis = encoding_rs::SHIFT_JIS.encode("請求書").0.into_owned();
        assert_eq!(super::decode_with_charset(sjis.clone(), Some("text/html; charset=Shift_JIS")), "請求書");
        let mut page = b"<meta charset=\"shift_jis\">".to_vec();
        page.extend(&sjis);
        assert!(super::decode_with_charset(page, None).ends_with("請求書"));
        assert_eq!(super::decode_with_charset("請求書".as_bytes().to_vec(), None), "請求書");
    }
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

