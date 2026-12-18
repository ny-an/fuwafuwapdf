//! fuwafuwapdf: resources over HTTP(S), as wkhtmltopdf loads them.
//!
//! A document given as a URL, and the `http:` / `https:` stylesheets, images
//! and fonts of any document, are fetched one hop at a time: Raikiri follows
//! the redirects itself, under its own checks.

use raikiri_traits::net::{FetchOutcome, FetchedResource, NetworkError, Request};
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

/// GET `url`, one hop.
pub fn get(url: &Url) -> Result<Response, NetworkError> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(NetworkError::Other(format!("not an HTTP URL: {url}")));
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
