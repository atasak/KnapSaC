//! The real download of the package index, over HTTPS with `ureq` (see "The
//! crate" in `doc/dev/conventions.md`).

use std::time::Duration;

use ureq::Agent;
use ureq::http::StatusCode;
use ureq::tls::{RootCerts, TlsConfig};

use super::{Download, Downloaded};

/// What the client answers without the feature `real-directories`, instead
/// of downloading.
pub const REFUSED: &str = "this build only reads a local index, and never downloads one; a build for real use needs the feature `real-directories`";

/// The download of the index over HTTPS, for the program. Certificates are
/// checked against the system's store, the proxy comes from `HTTPS_PROXY`,
/// `ALL_PROXY` and `NO_PROXY`, and a redirect to `http://` is an error.
///
/// Without the feature `real-directories`, which includes every test, it
/// never connects, and every download is [`Downloaded::Failed`] with
/// [`REFUSED`].
///
/// ```
/// use std::time::Duration;
/// use knapsac::index::{Download, Downloaded};
/// use knapsac::index::https::{HttpsClient, REFUSED};
///
/// let client = HttpsClient::new(Duration::from_secs(10), Duration::from_secs(60));
/// let result = client.download("https://www.sac-home.org/knapsac/index.toml", None);
/// assert_eq!(result, Downloaded::Failed(REFUSED.to_string()));
/// ```
#[derive(Debug)]
pub struct HttpsClient {
    agent: Agent,
}

impl HttpsClient {
    /// A client that waits at most `connect_timeout` for a connection, and
    /// `timeout` for the whole request. A timeout means that the server
    /// could not be reached.
    pub fn new(connect_timeout: Duration, timeout: Duration) -> Self {
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        let agent = Agent::config_builder()
            .https_only(true)
            .http_status_as_error(false)
            .timeout_connect(Some(connect_timeout))
            .timeout_global(Some(timeout))
            .tls_config(tls)
            .build()
            .new_agent();
        HttpsClient { agent }
    }
}

impl Download for HttpsClient {
    fn download(&self, url: &str, etag: Option<&str>) -> Downloaded {
        if !cfg!(feature = "real-directories") {
            return Downloaded::Failed(REFUSED.to_string());
        }
        let mut request = self.agent.get(url);
        if let Some(etag) = etag {
            request = request.header("If-None-Match", etag);
        }
        let mut response = match request.call() {
            Ok(response) => response,
            Err(error) => return Downloaded::Failed(error.to_string()),
        };
        let status = response.status();
        if status == StatusCode::NOT_MODIFIED {
            return Downloaded::NotModified;
        }
        if !status.is_success() {
            return Downloaded::Failed(format!("the server answered {status}"));
        }
        let etag = response
            .headers()
            .get("ETag")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        match response.body_mut().read_to_vec() {
            Ok(body) => Downloaded::New { body, etag },
            Err(error) => Downloaded::Failed(error.to_string()),
        }
    }
}
