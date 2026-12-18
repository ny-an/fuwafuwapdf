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

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .user_agent(concat!("fuwafuwapdf/", env!("CARGO_PKG_VERSION")))
            .build()
            .into()
    })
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
    if !matches!(url.scheme(), "http" | "https") {
        return Err(NetworkError::Other(format!("not an HTTP URL: {url}")));
    }
    if let Some((bytes, content_type, url)) = cache().lock().ok().and_then(|c| c.get(url).cloned()) {
        return Ok(Response::Body { bytes, content_type, url });
    }
    let mut response = agent()
        .get(url.as_str())
        .call()
        .map_err(|e| NetworkError::Other(format!("{url}: {e}")))?;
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
    if let Ok(mut c) = cache().lock() {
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
