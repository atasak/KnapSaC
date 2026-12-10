//! The package index (see `doc/design/package-index.md`): reading the file,
//! its location, and downloading it once per command into the central cache.
//!
//! [`Index::parse`] reads the file. [`location`] gives its location from
//! `KNAPSAC_INDEX`, which only the program reads. [`PackageIndex`] reads the
//! index the first time that a command needs it, from a file or with a
//! [`Download`], and keeps it for the rest of the command. The program
//! passes the real client, [`https::HttpsClient`]; tests pass the fake in
//! `knapsac::testing`.

pub mod https;
#[cfg(test)]
mod https_test;
#[cfg(test)]
mod index_test;

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use toml_edit::{Document, Item};

use crate::cache::{Cache, CacheError};
use crate::file_access::{self, FileAccessError};
use crate::manifest::git_url::{GitUrl, GitUrlError};
use crate::manifest::identifiers::{IdentifierError, PackageName};
use crate::manifest::toml_reading::describe;
use crate::output::Output;

/// The location of the package index for real use. It is only used with the
/// feature `real-directories`.
pub const DEFAULT_URL: &str = "https://www.sac-home.org/knapsac/index.toml";

/// The format of the index that this version of KnapSaC reads, its
/// `version`.
pub const FORMAT: i64 = 1;

/// The files in `<cache>/index/`.
const COPY: &str = "index.toml";
const URL: &str = "url";
const ETAG: &str = "etag";

/// Where the package index is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    /// A URL with `https`, which is downloaded.
    Url(String),
    /// An absolute path to a file, which is read directly.
    File(PathBuf),
}

impl fmt::Display for Location {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Location::Url(url) => formatter.write_str(url),
            Location::File(path) => write!(formatter, "{}", path.display()),
        }
    }
}

/// Why the location of the index cannot be used. It is only reported when a
/// command needs the index.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LocationError {
    /// `KNAPSAC_INDEX` is a relative path.
    #[error("KNAPSAC_INDEX is `{}`, which is not an absolute path", path.display())]
    NotAbsolute {
        /// The value of `KNAPSAC_INDEX`.
        path: PathBuf,
    },
    /// `KNAPSAC_INDEX` is a URL with another scheme than `https`.
    #[error("KNAPSAC_INDEX is `{url}`, which is not a URL with `https`")]
    NotHttps {
        /// The value of `KNAPSAC_INDEX`.
        url: String,
    },
    /// Without the feature `real-directories`, `KNAPSAC_INDEX` is not set.
    #[error(
        "KNAPSAC_INDEX is not set; this build only reads a local index, so set it to a file in the test directory, or use a build with the feature `real-directories`"
    )]
    Missing,
    /// Without the feature `real-directories`, `KNAPSAC_INDEX` is a URL.
    #[error(
        "KNAPSAC_INDEX is the URL `{url}`, but this build only reads a local index; set it to a file in the test directory, or use a build with the feature `real-directories`"
    )]
    OnlyLocal {
        /// The value of `KNAPSAC_INDEX`.
        url: String,
    },
}

/// An error of the package index.
#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    /// The location of the index cannot be used.
    #[error(transparent)]
    Location(#[from] LocationError),
    /// The index cannot be downloaded, and there is no copy.
    #[error("cannot download the package index {url}: {reason}")]
    Unreachable {
        /// The URL of the index.
        url: String,
        /// Why: what the server answered, or why it could not be reached.
        reason: String,
    },
    /// The index cannot be read: it is not TOML, or `version` or
    /// `[packages]` is missing or has the wrong type.
    #[error("the package index {location} is invalid: {problem}")]
    Invalid {
        /// Where the index comes from: its URL, its file, or the copy.
        location: String,
        /// What is wrong.
        problem: String,
    },
    /// The index has another `version`.
    #[error(
        "the package index {location} has the format {found} instead of {FORMAT}, so it needs a newer version of KnapSaC"
    )]
    OtherFormat {
        /// Where the index comes from.
        location: String,
        /// Its `version`.
        found: i64,
    },
    /// A dependency asks for a name whose entry is invalid.
    #[error("the index entry for {name} is invalid: {problem}")]
    InvalidEntry {
        /// The name, as the dependency gives it.
        name: PackageName,
        /// What is wrong with the entry.
        #[source]
        problem: EntryProblem,
    },
    /// The lock of the copy cannot be taken.
    #[error(transparent)]
    Cache(#[from] CacheError),
    /// An operation on the index's file or its copy failed.
    #[error(transparent)]
    FileAccess(#[from] FileAccessError),
}

/// What is wrong with an entry of the index, which is skipped until a
/// dependency asks for its name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EntryProblem {
    /// The name breaks the rules for names.
    #[error("its name breaks the rules for names")]
    Name(#[source] IdentifierError),
    /// The entry is not a table.
    #[error("it must be a table, not {0}")]
    NotATable(&'static str),
    /// The entry has no `git`.
    #[error("it has no `git`")]
    NoGit,
    /// `git` is not a string.
    #[error("its `git` must be a string, not {0}")]
    GitNotAString(&'static str),
    /// `git` is a URL that KnapSaC refuses.
    #[error("its `git` is refused")]
    RefusedUrl(#[source] GitUrlError),
    /// An index read from a URL names a repository on this machine, with a
    /// path or a `file://` URL.
    #[error("an index from a URL names only remote repositories, not {0}")]
    LocalRepository(String),
}

/// The package index, read and checked. Fields that KnapSaC does not know
/// are ignored, and invalid entries are kept only with their problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Index {
    entries: BTreeMap<String, Result<GitUrl, EntryProblem>>,
}

impl Index {
    /// Reads the text of an index. `location` says where it comes from,
    /// for errors.
    ///
    /// Only a text that is not TOML, a missing `version` or `[packages]`,
    /// either of the wrong type, and another `version` than [`FORMAT`] are
    /// errors. An invalid entry is skipped, and only [`Index::git`] gives
    /// its error. Entries with local repositories are accepted here, as in
    /// an index read from a file; [`PackageIndex::get`] refuses them in an
    /// index from a URL.
    ///
    /// ```
    /// use knapsac::index::Index;
    /// use knapsac::manifest::identifiers::PackageName;
    ///
    /// let text = "version = 1\n\n[packages]\nfft = { git = \"https://gitlab.com/sac/fft.git\" }\n";
    /// let index = Index::parse(text, "index.toml").unwrap();
    /// let fft = index.git(&PackageName::new("fft").unwrap()).unwrap().unwrap();
    /// assert_eq!(fft.as_str(), "https://gitlab.com/sac/fft.git");
    /// assert!(index.git(&PackageName::new("blas").unwrap()).unwrap().is_none());
    /// ```
    pub fn parse(text: &str, location: &str) -> Result<Index, IndexError> {
        let invalid = |problem: String| IndexError::Invalid {
            location: location.to_string(),
            problem,
        };
        let document = Document::parse(text)
            .map_err(|error| invalid(format!("it is not valid TOML: {}", error.message())))?;
        let table = document.as_table();
        let version = match table.get("version") {
            None => return Err(invalid("it has no `version`".to_string())),
            Some(item) => item.as_integer().ok_or_else(|| {
                invalid(format!(
                    "its `version` must be an integer, not {}",
                    describe(item)
                ))
            })?,
        };
        if version != FORMAT {
            return Err(IndexError::OtherFormat {
                location: location.to_string(),
                found: version,
            });
        }
        let packages = match table.get("packages") {
            None => return Err(invalid("it has no `[packages]`".to_string())),
            Some(item) => item.as_table_like().ok_or_else(|| {
                invalid(format!(
                    "its `packages` must be a table, not {}",
                    describe(item)
                ))
            })?,
        };
        let entries = packages
            .iter()
            .map(|(name, item)| (name.to_string(), entry(name, item)))
            .collect();
        Ok(Index { entries })
    }

    /// The URL of the repository of the package `name`, or `None` if the
    /// index does not list it. An invalid entry is
    /// [`IndexError::InvalidEntry`].
    pub fn git(&self, name: &PackageName) -> Result<Option<&GitUrl>, IndexError> {
        match self.entries.get(name.as_str()) {
            None => Ok(None),
            Some(Ok(url)) => Ok(Some(url)),
            Some(Err(problem)) => Err(IndexError::InvalidEntry {
                name: name.clone(),
                problem: problem.clone(),
            }),
        }
    }

    /// The index with every entry that names a repository on this machine
    /// made invalid, for an index read from a URL: its maintainers must not
    /// make KnapSaC read the user's own repositories.
    fn only_remote(mut self) -> Index {
        for entry in self.entries.values_mut() {
            if let Ok(url) = entry
                && url.is_local()
            {
                *entry = Err(EntryProblem::LocalRepository(url.to_string()));
            }
        }
        self
    }
}

/// Checks one entry of `[packages]`: its name, and its `git`. Other fields
/// are ignored.
fn entry(name: &str, item: &Item) -> Result<GitUrl, EntryProblem> {
    PackageName::new(name).map_err(EntryProblem::Name)?;
    let table = item
        .as_table_like()
        .ok_or_else(|| EntryProblem::NotATable(describe(item)))?;
    let git = table.get("git").ok_or(EntryProblem::NoGit)?;
    let url = git
        .as_str()
        .ok_or_else(|| EntryProblem::GitNotAString(describe(git)))?;
    GitUrl::new(url).map_err(EntryProblem::RefusedUrl)
}

/// The location of the index from `KNAPSAC_INDEX`, `knapsac_index`: a URL
/// with `https`, or an absolute path to a file. Without it, the location is
/// [`DEFAULT_URL`].
///
/// Without the feature `real-directories`, there is no default, and a URL
/// is refused: a missing `KNAPSAC_INDEX` is [`LocationError::Missing`], and
/// a URL [`LocationError::OnlyLocal`]. A file must then be inside a test
/// directory, which reading it checks.
///
/// ```
/// use std::ffi::OsStr;
/// use std::path::PathBuf;
/// use knapsac::index::{Location, location};
///
/// let given = location(Some(OsStr::new("/srv/index.toml"))).unwrap();
/// assert_eq!(given, Location::File(PathBuf::from("/srv/index.toml")));
/// assert!(location(Some(OsStr::new("index.toml"))).is_err());
/// ```
pub fn location(knapsac_index: Option<&OsStr>) -> Result<Location, LocationError> {
    let real = cfg!(feature = "real-directories");
    let Some(value) = knapsac_index else {
        return if real {
            Ok(Location::Url(DEFAULT_URL.to_string()))
        } else {
            Err(LocationError::Missing)
        };
    };
    if let Some(text) = value.to_str()
        && let Some((scheme, _)) = text.split_once("://")
    {
        let url = text.to_string();
        return if !scheme.eq_ignore_ascii_case("https") {
            Err(LocationError::NotHttps { url })
        } else if real {
            Ok(Location::Url(url))
        } else {
            Err(LocationError::OnlyLocal { url })
        };
    }
    let path = PathBuf::from(value);
    if path.is_absolute() {
        Ok(Location::File(path))
    } else {
        Err(LocationError::NotAbsolute { path })
    }
}

/// The download of the index. The program passes
/// [`https::HttpsClient`]; tests pass the fake in `knapsac::testing`.
pub trait Download {
    /// Downloads the file at `url`. `etag` is the `ETag` of the copy, if
    /// there is one, which is sent with `If-None-Match`.
    fn download(&self, url: &str, etag: Option<&str>) -> Downloaded;
}

/// The result of a [`Download`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Downloaded {
    /// The file has not changed since the copy with the `ETag` that was sent:
    /// a `304`.
    NotModified,
    /// The new file, with its `ETag` if the server sent one.
    New {
        /// The contents of the file.
        body: Vec<u8>,
        /// The `ETag` of the file.
        etag: Option<String>,
    },
    /// The server could not be reached, or gave an error. The text says why,
    /// such as the status that it answered.
    Failed(String),
}

/// The package index of one command. It is read the first time that the
/// command needs it, with [`PackageIndex::get`], and then kept.
pub struct PackageIndex {
    location: Result<Location, LocationError>,
    download: Box<dyn Download>,
    index: OnceCell<Index>,
}

impl fmt::Debug for PackageIndex {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PackageIndex")
            .field("location", &self.location)
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

impl PackageIndex {
    /// The index at `location`, from [`location`], whose error is only
    /// reported when the command needs the index. A URL is downloaded with
    /// `download`.
    pub fn new(location: Result<Location, LocationError>, download: Box<dyn Download>) -> Self {
        PackageIndex {
            location,
            download,
            index: OnceCell::new(),
        }
    }

    /// The location of the index, for messages, or an empty text if it
    /// cannot be used.
    pub fn location_text(&self) -> String {
        self.location
            .as_ref()
            .map_or_else(|_| String::new(), ToString::to_string)
    }

    /// The index, read the first time that this is called, and kept for
    /// later calls (see "Downloading it" in `doc/design/package-index.md`).
    ///
    /// A file is read directly, and `<cache>/index/` is neither read nor
    /// written. A URL is downloaded once, under the lock
    /// `<cache>/locks/index.lock`, with the `ETag` of the copy in
    /// `<cache>/index/` if the copy is of this URL. A new file replaces the
    /// copy, then its URL, then its `ETag`, each through `tmp/`; a `304`
    /// touches the copy. If the server cannot be reached or the download
    /// cannot be read, the copy of this URL is used with a warning that says
    /// how old it is; without one, it is an error. An index from a URL, or
    /// its copy, names only remote repositories: an entry with a path or a
    /// `file://` URL is invalid, and only an error when its name is asked
    /// for.
    ///
    /// ```
    /// use knapsac::cache::Cache;
    /// use knapsac::index::{PackageIndex, Location};
    /// use knapsac::manifest::identifiers::PackageName;
    /// use knapsac::testing::{FakeDownload, TestDir, no_output};
    ///
    /// let dir = TestDir::new();
    /// let file = dir.file("index.toml", "version = 1\n\n[packages]\nfft = { git = \"/fft\" }\n");
    /// let index = PackageIndex::new(Ok(Location::File(file)), Box::new(FakeDownload::new(vec![])));
    /// let cache = Cache::open(&dir.path().join("cache"), &no_output()).unwrap();
    /// let fft = PackageName::new("fft").unwrap();
    /// assert!(index.get(&cache, &no_output()).unwrap().git(&fft).unwrap().is_some());
    /// ```
    pub fn get(&self, cache: &Cache, output: &Output) -> Result<&Index, IndexError> {
        if let Some(index) = self.index.get() {
            return Ok(index);
        }
        let index = match &self.location {
            Err(error) => return Err(error.clone().into()),
            Ok(Location::File(path)) => read_file(path)?,
            Ok(Location::Url(url)) => self.download(url, cache, output)?,
        };
        Ok(self.index.get_or_init(|| index))
    }

    /// Downloads the index at `url`, as [`PackageIndex::get`] describes.
    fn download(&self, url: &str, cache: &Cache, output: &Output) -> Result<Index, IndexError> {
        let _lock = cache.lock_index(output)?;
        let copy = Copy::new(cache);
        let has_copy = copy.is_of(url)?;
        let etag = if has_copy { copy.etag()? } else { None };
        let reason = match self.download.download(url, etag.as_deref()) {
            Downloaded::NotModified if has_copy => {
                file_access::touch(&copy.path(COPY))?;
                return copy.read(url);
            }
            Downloaded::NotModified => {
                "the server answered that the file has not changed, but there is no copy"
                    .to_string()
            }
            Downloaded::New { body, etag } => match parse_download(&body, url) {
                Ok(index) => {
                    copy.replace(&body, url, etag.as_deref(), has_copy)?;
                    return Ok(index);
                }
                Err(error) if !has_copy => return Err(error),
                Err(error) => format!("the download cannot be read: {error}"),
            },
            Downloaded::Failed(reason) => reason,
        };
        if !has_copy {
            return Err(IndexError::Unreachable {
                url: url.to_string(),
                reason,
            });
        }
        let index = copy.read(url)?;
        let age = copy.age()?;
        output.warning(
            format!("cannot download the package index {url}: {reason}"),
            &[&format!("Using the copy from {} ago.", describe_age(age))],
        );
        Ok(index)
    }
}

/// Reads an index from a file.
fn read_file(path: &Path) -> Result<Index, IndexError> {
    let text = file_access::read_to_string(path)?;
    Index::parse(&text, &path.display().to_string())
}

/// Reads a downloaded index, which names only remote repositories.
fn parse_download(body: &[u8], url: &str) -> Result<Index, IndexError> {
    let text = std::str::from_utf8(body).map_err(|_| IndexError::Invalid {
        location: url.to_string(),
        problem: "it is not UTF-8".to_string(),
    })?;
    Ok(Index::parse(text, url)?.only_remote())
}

/// The copy of the index in `<cache>/index/`, with its `url` and `etag`.
struct Copy {
    dir: PathBuf,
    tmp: PathBuf,
}

impl Copy {
    fn new(cache: &Cache) -> Self {
        Copy {
            dir: cache.root().join("index"),
            tmp: cache.root().join("tmp/index"),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// Whether there is a copy of the index at `url`: `url` holds this URL,
    /// and the copy exists.
    fn is_of(&self, url: &str) -> Result<bool, IndexError> {
        let Some(found) = read_if_exists(&self.path(URL))? else {
            return Ok(false);
        };
        Ok(found == url && file_access::exists(&self.path(COPY))?)
    }

    /// The `ETag` of the copy, if there is one.
    fn etag(&self) -> Result<Option<String>, IndexError> {
        read_if_exists(&self.path(ETAG))
    }

    /// Reads the copy, which came from `url`, so it names only remote
    /// repositories.
    fn read(&self, url: &str) -> Result<Index, IndexError> {
        let text = file_access::read_to_string(&self.path(COPY))?;
        let location = format!("{url}, in the copy {}", self.dir.display());
        Ok(Index::parse(&text, &location)?.only_remote())
    }

    /// The time since the copy was written or last touched.
    fn age(&self) -> Result<Duration, IndexError> {
        let path = self.path(COPY);
        let modified =
            file_access::metadata(&path)?
                .modified()
                .map_err(|source| FileAccessError::Io {
                    operation: "read the time of change of",
                    path,
                    source,
                })?;
        Ok(SystemTime::now()
            .duration_since(modified)
            .unwrap_or(Duration::ZERO))
    }

    /// Replaces the copy with `body`, the index at `url`, then `url`, then
    /// its `etag`, or removes `etag` without one. If the copy was not of
    /// `url`, `url` and `etag` are removed first. If writing then stops, the
    /// copy has no `url`, which counts as no copy: the copy of `url` is never
    /// used as the fallback for another URL, and an `ETag` of another URL is
    /// never sent to this one.
    fn replace(
        &self,
        body: &[u8],
        url: &str,
        etag: Option<&str>,
        had_copy: bool,
    ) -> Result<(), IndexError> {
        file_access::create_dir_all(&self.dir)?;
        file_access::create_dir_all(&self.tmp)?;
        if !had_copy {
            remove_if_exists(&self.path(URL))?;
            remove_if_exists(&self.path(ETAG))?;
        }
        self.write(COPY, body)?;
        self.write(URL, url.as_bytes())?;
        match etag {
            Some(etag) => self.write(ETAG, etag.as_bytes()),
            None => remove_if_exists(&self.path(ETAG)),
        }
    }

    /// Writes the file `name` through `tmp/index/`, so that another process
    /// reads either the old file or the new one.
    fn write(&self, name: &str, contents: &[u8]) -> Result<(), IndexError> {
        let tmp = self.tmp.join(name);
        file_access::write_synced(&tmp, contents)?;
        file_access::rename(&tmp, &self.path(name))?;
        Ok(())
    }
}

/// The contents of a file, or `None` if it does not exist.
fn read_if_exists(path: &Path) -> Result<Option<String>, IndexError> {
    match file_access::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(FileAccessError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
            Ok(None)
        }
        Err(error) => Err(error.into()),
    }
}

/// Removes a file, if it exists.
fn remove_if_exists(path: &Path) -> Result<(), IndexError> {
    match file_access::remove_file(path) {
        Ok(()) => Ok(()),
        Err(FileAccessError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

/// An age in words, rounded down, such as `3 days`.
fn describe_age(age: Duration) -> String {
    let seconds = age.as_secs();
    let (number, unit) = match seconds {
        0..60 => return "less than a minute".to_string(),
        60..3600 => (seconds / 60, "minute"),
        3600..86400 => (seconds / 3600, "hour"),
        _ => (seconds / 86400, "day"),
    };
    let plural = if number == 1 { "" } else { "s" };
    format!("{number} {unit}{plural}")
}
