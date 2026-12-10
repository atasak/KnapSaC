//! The URLs of Git repositories, which KnapSaC checks before it uses them
//! (see "URLs" in `doc/design/central-cache.md`).
//!
//! Without the feature `real-directories`, [`file_access::git::check_remote`]
//! also refuses every remote outside the test directories, when `git` runs.
//!
//! [`file_access::git::check_remote`]: crate::file_access::git::check_remote

use std::fmt;

/// A URL that `git` may use: one that [`GitUrl::new`] allows.
///
/// ```
/// use knapsac::manifest::git_url::GitUrl;
///
/// assert!(GitUrl::new("https://gitlab.com/sac/numerics.git").is_ok());
/// assert!(GitUrl::new("git@github.com:sac/fft.git").is_ok());
/// assert!(GitUrl::new("/home/me/fft").is_ok());
/// assert!(GitUrl::new("ext::sh -c touch% /tmp/x").is_err());
/// assert!(GitUrl::new("../fft").is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GitUrl(String);

/// A URL that KnapSaC refuses.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the URL `{url}` is refused")]
pub struct GitUrlError {
    /// The URL as it was given.
    pub url: String,
    /// Why it is refused.
    #[source]
    pub reason: Refusal,
}

/// Why a URL is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The URL starts with `-`.
    #[error("it starts with `-`, so `git` could read it as an option")]
    StartsWithDash,
    /// The URL has the form `<transport>::<address>`.
    #[error("it has the form `{0}::<address>`, for which `git` runs a helper program")]
    Transport(String),
    /// The URL has a scheme other than `https`, `ssh`, `git` and `file`.
    #[error("its scheme `{0}` is not one of `https`, `ssh`, `git` and `file`")]
    Scheme(String),
    /// An scp-like URL whose user or host starts with `-`.
    #[error("its user or host starts with `-`, which `git` would pass to `ssh` as an option")]
    ScpDash,
    /// An scp-like URL whose host is empty or has other characters than
    /// letters, digits, `.` and `-`, and is not an IPv6 address in `[…]`.
    #[error("its host `{0}` is not letters, digits, `.` and `-`, or an IPv6 address in `[…]`")]
    ScpHost(String),
    /// A path that is not absolute.
    #[error("it is a relative path, which would depend on the directory that KnapSaC runs in")]
    RelativePath,
}

/// The schemes that KnapSaC allows in `<scheme>://…`.
const SCHEMES: [&str; 4] = ["https", "ssh", "git", "file"];

impl GitUrl {
    /// Checks a URL, in the order of the design:
    ///
    /// 1. A URL that starts with `-` is refused.
    /// 2. `<transport>::<address>` is refused.
    /// 3. `<scheme>://…` is allowed only for `https`, `ssh`, `git` and `file`.
    /// 4. A URL with a `:` before its first `/` is scp-like,
    ///    `[<user>@]<host>:<path>`. The host consists of letters, digits, `.`
    ///    and `-`, or is an IPv6 address in `[…]`. Neither the user nor the
    ///    host may start with `-`.
    /// 5. Anything else is a path, which must be absolute.
    pub fn new(url: &str) -> Result<Self, GitUrlError> {
        match refusal(url) {
            None => Ok(GitUrl(url.to_string())),
            Some(reason) => Err(GitUrlError {
                url: url.to_string(),
                reason,
            }),
        }
    }

    /// The URL as it was given.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether the URL names a repository on this machine: a path, or a URL
    /// with `file`.
    ///
    /// ```
    /// use knapsac::manifest::git_url::GitUrl;
    ///
    /// assert!(GitUrl::new("/srv/git/fft").unwrap().is_local());
    /// assert!(GitUrl::new("FILE:///srv/git/fft").unwrap().is_local());
    /// assert!(!GitUrl::new("https://gitlab.com/sac/fft.git").unwrap().is_local());
    /// assert!(!GitUrl::new("git@github.com:sac/fft.git").unwrap().is_local());
    /// ```
    pub fn is_local(&self) -> bool {
        let scheme = self.0.split_once("://").map(|(scheme, _)| scheme);
        self.0.starts_with('/') || scheme.is_some_and(|scheme| scheme.eq_ignore_ascii_case("file"))
    }
}

impl fmt::Display for GitUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Why `url` is refused, or `None` if it is allowed.
fn refusal(url: &str) -> Option<Refusal> {
    if url.starts_with('-') {
        return Some(Refusal::StartsWithDash);
    }
    // `git` reads the characters of a scheme at the start, as in
    // `is_urlschemechar` in its `transport.c`.
    let scheme_length = url
        .char_indices()
        .find(|&(index, c)| {
            let allowed = if index == 0 {
                c.is_ascii_alphabetic()
            } else {
                c.is_ascii_alphanumeric() || "+.-".contains(c)
            };
            !allowed
        })
        .map_or(url.len(), |(index, _)| index);
    let (scheme, rest) = url.split_at(scheme_length);
    if !scheme.is_empty() && rest.starts_with("::") {
        return Some(Refusal::Transport(scheme.to_string()));
    }
    if !scheme.is_empty() && rest.starts_with("://") {
        let lowercase = scheme.to_ascii_lowercase();
        return if SCHEMES.contains(&lowercase.as_str()) {
            None
        } else {
            Some(Refusal::Scheme(scheme.to_string()))
        };
    }
    let first_slash = url.find('/').unwrap_or(url.len());
    if url[..first_slash].contains(':') {
        return scp_refusal(url);
    }
    if url.starts_with('/') {
        None
    } else {
        Some(Refusal::RelativePath)
    }
}

/// Why an scp-like URL, `[<user>@]<host>:<path>`, is refused, or `None`.
fn scp_refusal(url: &str) -> Option<Refusal> {
    // The user ends at the last `@` before the host. A host in `[…]` may
    // itself contain `:`.
    let before_colon = &url[..url.find(':').unwrap_or(url.len())];
    let (user, host_and_path) = match before_colon.rfind('@') {
        Some(at) => (Some(&url[..at]), &url[at + 1..]),
        None => (None, url),
    };
    let host = if host_and_path.starts_with('[') {
        match host_and_path.find(']') {
            Some(end) if host_and_path[end + 1..].starts_with(':') => &host_and_path[..=end],
            _ => return Some(Refusal::ScpHost(host_and_path.to_string())),
        }
    } else {
        &host_and_path[..host_and_path.find(':').unwrap_or(host_and_path.len())]
    };
    if user.is_some_and(|user| user.starts_with('-')) || host.starts_with('-') {
        return Some(Refusal::ScpDash);
    }
    let valid_host = if let Some(address) = host.strip_prefix('[') {
        let address = address.strip_suffix(']').unwrap_or(address);
        !address.is_empty()
            && address
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
    } else {
        !host.is_empty()
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    };
    if valid_host {
        None
    } else {
        Some(Refusal::ScpHost(host.to_string()))
    }
}
