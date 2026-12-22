//! fuwafuwapdf: resources over HTTP(S), as wkhtmltopdf loads them.
//!
//! A document given as a URL, and the `http:` / `https:` stylesheets, images
//! and fonts of any document, are fetched one hop at a time: Raikiri follows
//! the redirects itself, under its own checks.

use raikiri_traits::net::{FetchOutcome, FetchedResource, NetworkError, Request};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use url::Url;

/// How long one request may take, connection and body together.
pub const TIMEOUT: Duration = Duration::from_secs(30);
/// The largest body read for one resource.
pub const MAX_BODY: u64 = 64 * 1024 * 1024;

/// fuwafuwapdf: what wkhtmltopdf's options add to the requests.
#[derive(Default)]
pub struct RequestOptions {
    /// `--cookie`: sent with every request, whatever its host, as
    /// wkhtmltopdf sends them.
    pub cookies: Vec<(String, String)>,
    /// `--custom-header`: sent with the pages, and with
    /// `--custom-header-propagation` with every resource.
    pub headers: Vec<(String, String)>,
    pub propagate_headers: bool,
    /// `--username` and `--password`: given to the hosts of the pages that
    /// ask for them (401).
    pub login: Option<(String, String)>,
    /// `--post`: the pages are asked for with these fields.
    pub post: Vec<(String, String)>,
    /// `--proxy`, and the hosts it is not used for (`--bypass-proxy-for`).
    pub proxy: Option<String>,
    pub no_proxy: Vec<String>,
}

pub static REQUEST_OPTIONS: OnceLock<RequestOptions> = OnceLock::new();

fn options() -> &'static RequestOptions {
    REQUEST_OPTIONS.get_or_init(Default::default)
}

/// The hosts (with their ports) of pages that asked for a login.
fn logins() -> &'static std::sync::Mutex<std::collections::HashSet<String>> {
    static HOSTS: OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    HOSTS.get_or_init(Default::default)
}

fn origin(url: &Url) -> String {
    url.origin().ascii_serialization()
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().fold(0_u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - chunk.len()));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(DIGITS[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// `fields` as `application/x-www-form-urlencoded`, a space as `%20`.
fn form(fields: &[(String, String)]) -> String {
    let encode = |text: &str| -> String {
        text.bytes()
            .map(|b| match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(b).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    fields.iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&")
}

/// Check `--proxy` before any request is made.
pub fn check_proxy(proxy: &str) -> Result<(), String> {
    ureq::Proxy::new(proxy).map(|_| ()).map_err(|e| e.to_string())
}

fn agent(url: &Url) -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    static PROXIED: OnceLock<ureq::Agent> = OnceLock::new();
    let options = options();
    let bypassed = |host: &str| options.no_proxy.iter().any(|h| h.eq_ignore_ascii_case(host));
    if let Some(proxy) = &options.proxy
        && !url.host_str().is_some_and(bypassed)
        && let Ok(proxy) = ureq::Proxy::new(proxy)
    {
        return PROXIED.get_or_init(|| new_agent(Some(proxy)));
    }
    AGENT.get_or_init(|| new_agent(None))
}

fn new_agent(proxy: Option<ureq::Proxy>) -> ureq::Agent {
    let mut builder = ureq::Agent::config_builder();
    if let Some(proxy) = proxy {
        builder = builder.proxy(Some(proxy));
    }
        builder
            .timeout_global(Some(TIMEOUT))
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .user_agent(concat!("fuwafuwapdf/", env!("CARGO_PKG_VERSION")))
            .build()
            .into()
}

/// A response: its body, `Content-Type` and the URL it came from, or the
/// redirect it is.
pub enum Response {
    Body {
        bytes: Vec<u8>,
        content_type: Option<String>,
        url: Url,
    },
    Redirect {
        location: Url,
        status: u16,
    },
}

type Cached = (Vec<u8>, Option<String>, Url);

/// Responses already fetched in this run: the image command lays a page
/// out more than once, and each layout asks for the same resources.
fn cache() -> &'static std::sync::Mutex<std::collections::HashMap<Url, Cached>> {
    static CACHE: OnceLock<std::sync::Mutex<std::collections::HashMap<Url, Cached>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// GET `url`, one hop.
pub fn get(url: &Url) -> Result<Response, NetworkError> {
    request(url, false, false)
}

/// Ask for `url`, one hop, as a page rather than a resource of one: with
/// `--custom-header`, `--username`, and with `--post` when `post`.
pub fn get_page(url: &Url, post: bool) -> Result<Response, NetworkError> {
    request(url, true, post)
}

fn send(url: &Url, page: bool, post: bool) -> Result<ureq::http::Response<ureq::Body>, NetworkError> {
    let options = options();
    let mut headers: Vec<(&str, String)> = Vec::new();
    if !options.cookies.is_empty() {
        let cookies: Vec<String> = options.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect();
        headers.push(("Cookie", cookies.join("; ")));
    }
    if page || options.propagate_headers {
        headers.extend(options.headers.iter().map(|(k, v)| (k.as_str(), v.clone())));
    }
    if let Some((user, password)) = &options.login
        && logins().lock().is_ok_and(|hosts| hosts.contains(&origin(url)))
    {
        headers.push(("Authorization", format!("Basic {}", base64(format!("{user}:{password}").as_bytes()))));
    }
    let agent = agent(url);
    let sent = if post && !options.post.is_empty() {
        let mut request = agent.post(url.as_str()).header("Content-Type", "application/x-www-form-urlencoded");
        for (name, value) in &headers {
            request = request.header(*name, value);
        }
        request.send(form(&options.post).as_str())
    } else {
        let mut request = agent.get(url.as_str());
        for (name, value) in &headers {
            request = request.header(*name, value);
        }
        request.call()
    };
    sent.map_err(|e| NetworkError::Other(format!("{url}: {e}")))
}

fn request(url: &Url, page: bool, post: bool) -> Result<Response, NetworkError> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(NetworkError::Other(format!("not an HTTP URL: {url}")));
    }
    let post = post && !options().post.is_empty();
    if !post && let Some((bytes, content_type, url)) = cache().lock().ok().and_then(|c| c.get(url).cloned()) {
        return Ok(Response::Body { bytes, content_type, url });
    }
    let mut response = send(url, page, post)?;
    if response.status().as_u16() == 401
        && page
        && options().login.is_some()
        && logins().lock().is_ok_and(|mut hosts| hosts.insert(origin(url)))
    {
        response = send(url, page, post)?;
    }
    let status = response.status().as_u16();
    if (300..400).contains(&status)
        && let Some(location) = response
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| url.join(v).ok())
    {
        return Ok(Response::Redirect { location, status });
    }
    if status >= 400 {
        return Err(NetworkError::Http(status));
    }
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let bytes = response
        .body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_to_vec()
        .map_err(|e| NetworkError::Other(format!("{url}: {e}")))?;
    if !post && let Ok(mut c) = cache().lock() {
        c.insert(url.clone(), (bytes.clone(), content_type.clone(), url.clone()));
    }
    Ok(Response::Body {
        bytes,
        content_type,
        url: url.clone(),
    })
}

/// [`get`] as a network provider's hop.
pub(crate) fn fetch_one_hop(request: Request) -> Result<FetchOutcome, NetworkError> {
    Ok(match get(&request.url)? {
        Response::Body {
            bytes,
            content_type,
            url,
        } => {
            // The MIME type alone: `text/css; charset=utf-8` is `text/css`.
            let mime = content_type
                .as_deref()
                .map(|t| t.split(';').next().unwrap_or(t).trim().to_ascii_lowercase());
            FetchOutcome::Body(FetchedResource::new(bytes.into(), url).content_type(mime))
        }
        Response::Redirect { location, status } => FetchOutcome::Redirect { location, status },
    })
}

/// fuwafuwapdf: which local files a document may read, as wkhtmltopdf's
/// `--enable-local-file-access` and `--allow`. Unset, the document's own
/// directory is readable (fulgur's rule).
pub enum LocalFiles {
    /// Every file.
    Any,
    /// Files inside these directories (none at all when empty).
    Inside(Vec<PathBuf>),
}

pub static LOCAL_FILES: OnceLock<LocalFiles> = OnceLock::new();

/// A `file:` request under [`LOCAL_FILES`], or `None` when it is unset.
pub(crate) fn fetch_local(request: &Request) -> Option<Result<FetchOutcome, NetworkError>> {
    let rule = LOCAL_FILES.get()?;
    let refuse = || NetworkError::Other(format!(
        "blocked local file {} (use --enable-local-file-access or --allow <folder>)",
        request.url
    ));
    let path = match request.url.to_file_path().ok().and_then(|p| p.canonicalize().ok()) {
        Some(path) => path,
        None => return Some(Err(refuse())),
    };
    let allowed = match rule {
        LocalFiles::Any => true,
        LocalFiles::Inside(roots) => roots.iter().any(|root| path.starts_with(root)),
    };
    if !allowed || !path.is_file() {
        return Some(Err(refuse()));
    }
    Some(
        std::fs::read(&path)
            .map(|bytes| {
                FetchOutcome::Body(
                    FetchedResource::new(bytes.into(), request.url.clone())
                        .content_type(crate::files::content_type(&path).map(str::to_owned)),
                )
            })
            .map_err(NetworkError::Io),
    )
}
