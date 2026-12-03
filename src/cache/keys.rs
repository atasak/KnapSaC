//! The keys of the cache, from which the paths of its entries are made (see
//! "Keys" in `doc/design/central-cache.md`).

use std::fmt;

use sha2::{Digest, Sha256};

use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::PackageName;

/// The first 16 hexadecimal digits of a SHA-256, in lowercase, as in the
/// keys of the cache.
///
/// ```
/// use knapsac::cache::keys::ShortHash;
///
/// assert_eq!(ShortHash::of(b"abc").as_str(), "ba7816bf8f01cfea");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShortHash(String);

impl ShortHash {
    /// The first 16 hexadecimal digits of the SHA-256 of `data`.
    pub fn of(data: &[u8]) -> Self {
        ShortHash(
            Sha256::digest(data)[..8]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
        )
    }

    /// The 16 digits.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ShortHash {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The normalized URL of a repository: its URL with the scheme and host in
/// lowercase, and without a trailing `/` or `.git`.
///
/// An scp-like URL keeps its form, with the host in lowercase. A path is not
/// resolved, so it keeps its symbolic links and its case.
///
/// ```
/// use knapsac::cache::keys::normalized_url;
/// use knapsac::manifest::git_url::GitUrl;
///
/// let url = GitUrl::new("https://GitLab.com/sac/numerics.git/").unwrap();
/// assert_eq!(normalized_url(&url), "https://gitlab.com/sac/numerics");
/// let url = GitUrl::new("git@GitHub.com:sac/fft.git").unwrap();
/// assert_eq!(normalized_url(&url), "git@github.com:sac/fft");
/// ```
pub fn normalized_url(url: &GitUrl) -> String {
    let url = url.as_str();
    let lowercased = match split_scheme(url) {
        Some((scheme, rest)) => {
            // The authority, `[<user>@]<host>[:<port>]`, ends at the first `/`.
            let authority_end = rest.find('/').unwrap_or(rest.len());
            let (authority, path) = rest.split_at(authority_end);
            let (user, host) = split_user(authority);
            format!(
                "{}://{user}{}{path}",
                scheme.to_ascii_lowercase(),
                host.to_ascii_lowercase()
            )
        }
        None => match split_scp(url) {
            Some((user, host, path)) => {
                format!("{user}{}:{path}", host.to_ascii_lowercase())
            }
            None => url.to_string(),
        },
    };
    let trimmed = lowercased.trim_end_matches('/');
    let trimmed = trimmed.strip_suffix(".git").unwrap_or(trimmed);
    trimmed.trim_end_matches('/').to_string()
}

/// The scheme and the rest after `://`, for a URL of the form
/// `<scheme>://…`.
fn split_scheme(url: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    let mut chars = scheme.chars();
    let is_scheme = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c));
    is_scheme.then_some((scheme, rest))
}

/// The user with its `@`, or nothing, and the rest of an authority or an
/// scp-like URL. The user ends at the last `@` before the first `:`, as
/// [`GitUrl::new`] reads it.
fn split_user(text: &str) -> (&str, &str) {
    let before_colon = &text[..text.find(':').unwrap_or(text.len())];
    match before_colon.rfind('@') {
        Some(at) => text.split_at(at + 1),
        None => ("", text),
    }
}

/// The user with its `@`, the host and the path of an scp-like URL,
/// `[<user>@]<host>:<path>`, or `None` for a path.
fn split_scp(url: &str) -> Option<(&str, &str, &str)> {
    let first_slash = url.find('/').unwrap_or(url.len());
    if !url[..first_slash].contains(':') {
        return None;
    }
    let (user, host_and_path) = split_user(url);
    // A host in `[…]` may itself contain `:`.
    let host_end = if host_and_path.starts_with('[') {
        host_and_path.find(']').map_or(0, |end| end + 1)
    } else {
        host_and_path.find(':').unwrap_or(host_and_path.len())
    };
    let (host, path) = host_and_path.split_at(host_end);
    Some((user, host, path.strip_prefix(':').unwrap_or(path)))
}

/// `<repo-key>`: the key of a repository in `src/` and `manifest/`.
///
/// It is the last part of the path of the [normalized URL](normalized_url),
/// followed by `-` and the [`ShortHash`] of the normalized URL. In the
/// readable part, ASCII letters become lowercase, and every character other
/// than an ASCII letter, a digit, `-` and `_` becomes `_`.
///
/// ```
/// use knapsac::cache::keys::{RepoKey, ShortHash};
/// use knapsac::manifest::git_url::GitUrl;
///
/// let key = RepoKey::new(&GitUrl::new("https://gitlab.com/sac/Num.Erics.git").unwrap());
/// let hash = ShortHash::of(b"https://gitlab.com/sac/Num.Erics");
/// assert_eq!(key.as_str(), format!("num_erics-{hash}"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RepoKey(String);

impl RepoKey {
    /// The key of the repository at `url`.
    pub fn new(url: &GitUrl) -> Self {
        let normalized = normalized_url(url);
        let path = match split_scheme(&normalized) {
            Some((_, rest)) => rest.find('/').map_or("", |start| &rest[start..]),
            None => match split_scp(&normalized) {
                Some((_, _, path)) => path,
                None => &normalized,
            },
        };
        let last = path.rsplit('/').next().unwrap_or(path);
        let readable: String = last
            .chars()
            .map(|c| match c {
                'A'..='Z' => c.to_ascii_lowercase(),
                'a'..='z' | '0'..='9' | '-' | '_' => c,
                _ => '_',
            })
            .collect();
        RepoKey(format!(
            "{readable}-{}",
            ShortHash::of(normalized.as_bytes())
        ))
    }

    /// The key as a name in a path.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RepoKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// `<package-key>`: the key of a package in `scan/` and `build/`.
///
/// It is the package's name, followed by `-` and the [`ShortHash`] of the
/// [normalized URL](normalized_url) of its repository. The package's directory
/// in the repository is not part of it.
///
/// ```
/// use knapsac::cache::keys::{PackageKey, ShortHash};
/// use knapsac::manifest::git_url::GitUrl;
/// use knapsac::manifest::identifiers::PackageName;
///
/// let name = PackageName::new("blas").unwrap();
/// let url = GitUrl::new("https://gitlab.com/sac/numerics.git").unwrap();
/// let hash = ShortHash::of(b"https://gitlab.com/sac/numerics");
/// assert_eq!(PackageKey::new(&name, &url).as_str(), format!("blas-{hash}"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageKey(String);

impl PackageKey {
    /// The key of the package `name` in the repository at `url`.
    pub fn new(name: &PackageName, url: &GitUrl) -> Self {
        PackageKey(format!(
            "{name}-{}",
            ShortHash::of(normalized_url(url).as_bytes())
        ))
    }

    /// The key as a name in a path.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PackageKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
