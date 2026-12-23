//! Shared parts of the `fuwafuwapdf` and `fuwafuwapdf-image` commands.

pub mod charts;
pub mod header_html;
pub mod legacy;
pub mod merge;
pub mod options;
pub mod outline;
pub mod page_css;
pub mod scale;
pub mod toc;
pub mod windows;

use std::io::Read;
use std::path::PathBuf;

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
pub fn with_charts(source: String, font: Option<&str>) -> Result<String, Box<dyn std::error::Error>> {
    if !charts::has_charts(&source) {
        return Ok(source);
    }
    let font = font
        .map(str::to_owned)
        .or_else(|| std::env::var("FUWAFUWAPDF_CHART_FONT").ok())
        .unwrap_or_else(|| "sans-serif".into());
    Ok(charts::render_charts(&source, &font)?)
}

/// Why system fonts are missing, when they are: on Linux they come from
/// fontconfig, loaded at run time.
pub fn missing_fonts() -> Option<&'static str> {
    #[cfg(target_os = "linux")]
    if fontconfig_sys::statics::LIB_RESULT.is_err() {
        return Some("fontconfig (libfontconfig.so.1) is not installed, so no system font can be used; install fontconfig and fonts (e.g. apt install fontconfig fonts-ipaexfont)");
    }
    None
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
    render_pages(html, base, config, user_css, true)
}

/// [`render`] for a document that is to come on one tall page, which holds
/// the whole of a long table.
pub fn render_one_page(
    html: &str,
    base: &Base,
    config: &fulgur_core::config::Config,
    user_css: Option<&str>,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    render_pages(html, base, config, user_css, false)
}

fn render_pages(
    html: &str,
    base: &Base,
    config: &fulgur_core::config::Config,
    user_css: Option<&str>,
    row_windows: bool,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut bundle = fulgur_core::AssetBundle::default();
    if let Some(css) = user_css {
        bundle.add_css(css);
    }
    let mut options = fulgur_raikiri::RenderOptions {
        assets: user_css.map(|_| &bundle),
        ..Default::default()
    };
    if !row_windows {
        options.row_windows = None;
    }
    Ok(match base {
        Base::Dir(dir) => fulgur_raikiri::render_html_with_options(html, dir.as_deref(), config, &options)?,
        Base::Url(url) => fulgur_raikiri::render_html_at_url(html, url, config, &options)?,
    })
}

/// [`render`], and how wide the content is against the page area: over 1 when
/// some of it runs off the right of the page.
pub fn render_measured(
    html: &str,
    base: &Base,
    config: &fulgur_core::config::Config,
    user_css: Option<&str>,
) -> Result<(Vec<u8>, f32), Box<dyn std::error::Error>> {
    use std::sync::atomic::Ordering::Relaxed;
    fulgur_raikiri::CONTENT_WIDTH.store(0, Relaxed);
    let pdf = render(html, base, config, user_css)?;
    Ok((pdf, f32::from_bits(fulgur_raikiri::CONTENT_WIDTH.load(Relaxed))))
}

/// Whether to lay out as the current CSS specifications say rather than as
/// WebKit 2012 (wkhtmltopdf) did: `--fuwafuwapdf-modern` among the arguments,
/// or `FUWAFUWAPDF_MODERN` set to anything but empty or `0` (for callers such
/// as snappy that only pass wkhtmltopdf's own options).
pub fn modern(argv: &[String]) -> bool {
    argv.iter().any(|a| a == "--fuwafuwapdf-modern")
        || std::env::var("FUWAFUWAPDF_MODERN").is_ok_and(|v| !v.is_empty() && v != "0")
}

/// Whether [`set_wk_compat`] turned the compatibility on.
pub(crate) static WK_COMPAT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Turn on the engine's wkhtmltopdf compatibility switches, unless `modern`.
/// `pdf`: the PDF command, which also truncates the margins at the top of a
/// page. Returns whether they are on.
pub fn set_wk_compat(modern: bool, pdf: bool) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    let on = !modern;
    WK_COMPAT.store(on, Relaxed);
    fulgur_raikiri::WK_SLANT.store(on, Relaxed);
    // Margins at the top of a page are truncated, as in wkhtmltopdf.
    raikiri_dom::WK_PAGE_TOP_MARGINS.store(on && pdf, Relaxed);
    // Content is cut at the sides of the page area, and shrinks to fit it.
    fulgur_raikiri::WK_PAGE_AREA.store(on && pdf, Relaxed);
    // Fixed boxes are placed once, against the whole document.
    raikiri_dom::WK_FIXED_ONCE.store(on && pdf, Relaxed);
    // Table columns and cells sized as WebKit 2012 sizes them.
    raikiri_dom::WK_FIXED_TABLE_WIDTHS.store(on, Relaxed);
    raikiri_dom::WK_CELL_PADDING_BASIS.store(on, Relaxed);
    raikiri_style::WK_CELL_MAX_WIDTH.store(on, Relaxed);
    // Line heights cut to whole pixels; a line break between two wide
    // characters kept as a space.
    shodo::WK_INTEGER_LINE_HEIGHT.store(on, Relaxed);
    shodo::WK_KEEP_WIDE_BREAK.store(on, Relaxed);
    windows::use_fonts(on);
    on
}

/// Drop CSS declarations that use `var()`, as wkhtmltoimage (WebKit 2012)
/// does, unless `keep` (`--fuwafuwapdf-css-var`).
pub fn set_css_var(keep: bool) {
    raikiri_style::WK_IGNORE_VAR.store(!keep, std::sync::atomic::Ordering::Relaxed);
}

/// Apply wkhtmltopdf's local-file rules: no local file unless
/// `--enable-local-file-access`, or inside a folder given with `--allow`.
pub fn set_local_file_access(opts: &options::Opts) {
    use fulgur_raikiri::web::{LOCAL_FILES, LocalFiles};
    let rule = if opts.flag("enable-local-file-access") {
        LocalFiles::Any
    } else {
        LocalFiles::Inside(
            opts.multi
                .get("allow")
                .into_iter()
                .flatten()
                .filter_map(|p| std::path::Path::new(p).canonicalize().ok())
                .collect(),
        )
    };
    let _ = LOCAL_FILES.set(rule);
}

/// Apply the options of the requests: cookies, headers, login, proxy.
pub fn set_request_options(opts: &options::Opts) -> Result<(), UsageError> {
    use fulgur_raikiri::web::{REQUEST_OPTIONS, RequestOptions, check_proxy};
    let proxy = opts.value("proxy").filter(|p| !p.eq_ignore_ascii_case("none")).map(str::to_owned);
    if let Some(proxy) = &proxy {
        check_proxy(proxy).map_err(|e| UsageError(format!("--proxy: {e}")))?;
    }
    let _ = REQUEST_OPTIONS.set(RequestOptions {
        cookies: opts.pairs("cookie"),
        headers: opts.pairs("custom-header"),
        propagate_headers: opts.switch("custom-header-propagation", "no-custom-header-propagation", false),
        login: opts.value("username").map(|user| (user.to_owned(), opts.value("password").unwrap_or("").to_owned())),
        post: opts.pairs("post"),
        proxy,
        no_proxy: opts.multi.get("bypass-proxy-for").cloned().unwrap_or_default(),
    });
    Ok(())
}

/// Apply the options that change how everything is drawn: `--grayscale`,
/// `--no-images`, `--no-background` and `--minimum-font-size`. Returns CSS
/// for the user stylesheet.
pub fn set_drawing_options(opts: &options::Opts) -> Result<String, UsageError> {
    use std::sync::atomic::Ordering::Relaxed;
    fulgur_raikiri::GRAYSCALE.store(opts.flag("grayscale"), Relaxed);
    let mut css = String::new();
    if !opts.switch("images", "no-images", true) {
        fulgur_raikiri::NO_IMAGES.store(true, Relaxed);
        css.push_str("img,input[type=image i]{visibility:hidden!important}");
    }
    if !opts.switch("background", "no-background", true) {
        css.push_str("*,*::before,*::after{background-color:transparent!important;background-image:none!important}");
    }
    if let Some(size) = opts.value("minimum-font-size") {
        let size: f32 = size
            .trim()
            .parse()
            .ok()
            .filter(|size: &f32| size.is_finite() && *size >= 0.0)
            .ok_or_else(|| UsageError("--minimum-font-size needs a number".into()))?;
        raikiri_style::WK_MIN_FONT_SIZE.store(size.to_bits(), Relaxed);
    }
    Ok(css)
}

/// The media wkhtmltopdf evaluates media queries against: screen (print with
/// `--print-media-type`), in a viewport of `--viewport-size`, which is
/// zero-sized when not given.
pub fn set_pdf_media(opts: &options::Opts) -> Result<(), UsageError> {
    use raikiri_style::{MediaContext, MediaType};
    let (w, h) = match opts.value("viewport-size") {
        Some(v) => {
            let mut it = v.trim().splitn(2, ['x', 'X']);
            let num = |s: Option<&str>| s.map(|s| s.trim().parse::<u32>());
            match (num(it.next()), num(it.next())) {
                (Some(Ok(w)), None) => (w, 0),
                (Some(Ok(w)), Some(Ok(h))) => (w, h),
                _ => return Err(UsageError("--viewport-size needs WIDTHxHEIGHT, e.g. 1280x1024".into())),
            }
        }
        None => (0, 0),
    };
    let kind = if opts.flag("print-media-type") { MediaType::Print } else { MediaType::Screen };
    let _ = raikiri_style::WK_MEDIA.set(MediaContext::with_viewport(kind, w, h));
    Ok(())
}

/// A screenshot's media: screen, as wide as the image.
pub fn set_image_media(width: f32, height: f32) {
    use raikiri_style::{MediaContext, MediaType};
    let _ = raikiri_style::WK_MEDIA.set(MediaContext::with_viewport(MediaType::Screen, width.round() as u32, height.round() as u32));
}

/// `--fuwafuwapdf-font` (or `FUWAFUWAPDF_FONT`): the font of text the
/// document does not style and of the page's header and footer, as CSS.
pub fn default_font_css(opts: &options::Opts) -> String {
    let font = opts.value("fuwafuwapdf-font").map(str::to_owned).or_else(|| std::env::var("FUWAFUWAPDF_FONT").ok());
    match font {
        Some(f) if !f.trim().is_empty() && !f.contains(['{', '}', ';', '<']) => {
            format!("html{{font-family:{f}}}@page{{font-family:{f}}}")
        }
        // Text without a font of its own is in Times New Roman on Windows,
        // and headers and footers are in Arial. A paragraph may leave one
        // line alone on a page (as everywhere in wkhtmltopdf).
        _ if cfg!(windows) && WK_COMPAT.load(std::sync::atomic::Ordering::Relaxed) => {
            ":where(html){font-family:serif;orphans:1;widows:1}@page{font-family:sans-serif}".into()
        }
        _ => String::new(),
    }
}

/// The `--user-style-sheet` file (a path or an http(s) URL), as text.
pub fn user_style_sheet(src: Option<&str>) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let Some(src) = src else { return Ok(None) };
    let (text, _) = read_input(src, None).map_err(|e| UsageError(format!("--user-style-sheet: {e}")))?;
    Ok(Some(text))
}

/// Read an input of the command: as [`read_input`], with the options that
/// only the pages themselves are asked for with (`--custom-header`, `--post`).
pub fn read_page(src: &str, encoding: Option<&str>) -> Result<(String, Base), Box<dyn std::error::Error>> {
    read(src, encoding, true)
}

pub fn read_input(src: &str, encoding: Option<&str>) -> Result<(String, Base), Box<dyn std::error::Error>> {
    read(src, encoding, false)
}

fn read(src: &str, encoding: Option<&str>, page: bool) -> Result<(String, Base), Box<dyn std::error::Error>> {
    if src == "-" {
        let mut data = Vec::new();
        std::io::stdin().read_to_end(&mut data)?;
        return Ok((decode_as(data, encoding, None)?, Base::Dir(std::env::current_dir().ok())));
    }
    let lower = src.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let mut url = fulgur_raikiri::Url::parse(src).map_err(|e| UsageError(format!("{src}: {e}")))?;
        // Follow redirects here: the document's URL is where it ends up.
        for hop in 0..10 {
            let response = if page { fulgur_raikiri::web::get_page(&url, hop == 0) } else { fulgur_raikiri::web::get(&url) };
            match response.map_err(|e| UsageError(format!("{src}: {e}")))? {
                fulgur_raikiri::web::Response::Redirect { location, .. } => url = location,
                fulgur_raikiri::web::Response::Body { bytes, content_type, url } => {
                    return Ok((decode_as(bytes, encoding, content_type.as_deref())?, Base::Url(url)));
                }
            }
        }
        return Err(UsageError(format!("{src}: too many redirects")).into());
    }
    let path = if lower.starts_with("file:") {
        fulgur_raikiri::Url::parse(src)
            .ok()
            .and_then(|u| u.to_file_path().ok())
            .ok_or_else(|| UsageError(format!("{src}: not a file URL")))?
    } else {
        PathBuf::from(src)
    };
    let data = std::fs::read(&path).map_err(|e| UsageError(format!("{src}: {e}")))?;
    let dir = path.parent().map(|p| if p.as_os_str().is_empty() { PathBuf::from(".") } else { p.to_path_buf() });
    Ok((decode_as(data, encoding, None)?, Base::Dir(dir)))
}

/// Bytes as text: in `encoding` (`--encoding`) when given, else by the BOM,
/// the charset of `content_type`, a `<meta>` charset in the first 4 KiB,
/// or else UTF-8.
pub fn decode_as(data: Vec<u8>, encoding: Option<&str>, content_type: Option<&str>) -> Result<String, UsageError> {
    if let Some(label) = encoding {
        let enc = encoding_rs::Encoding::for_label(label.trim().as_bytes())
            .ok_or_else(|| UsageError(format!("--encoding: unknown encoding \"{label}\"")))?;
        return Ok(enc.decode(&data).0.into_owned());
    }
    if let Some((enc, _)) = encoding_rs::Encoding::for_bom(&data) {
        return Ok(enc.decode(&data).0.into_owned());
    }
    Ok(decode_with_charset(data, content_type))
}

/// A fetched page as text: in the charset its `Content-Type` names, or else
/// the one a `<meta>` in its first 1024 bytes names, or else UTF-8.
pub fn decode_with_charset(data: Vec<u8>, content_type: Option<&str>) -> String {
    let label = content_type
        .and_then(|t| charset_in(t))
        .or_else(|| {
            let head = String::from_utf8_lossy(&data[..data.len().min(4096)]).to_ascii_lowercase();
            charset_in(&strip_comments(&head))
        });
    match label.and_then(|l| encoding_rs::Encoding::for_label(l.as_bytes())) {
        Some(enc) if enc != encoding_rs::UTF_8 => enc.decode(&data).0.into_owned(),
        _ => decode(data),
    }
}

fn strip_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        rest = rest[start..].find("-->").map_or("", |end| &rest[start + end + 3..]);
    }
    out + rest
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

