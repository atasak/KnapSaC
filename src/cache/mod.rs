//! The central cache (see `doc/design/central-cache.md`): its location, its
//! layout, and making its entries while other processes use it.
//!
//! [`Cache::open`] creates the cache if needed, checks its `version`, and
//! holds the shared lock on `cache.lock` until the [`Cache`] is dropped.
//! [`Cache::make_entry`] makes an [`Entry`] that does not exist yet, under the
//! entry's own lock, in `tmp/` first, so that an entry is only visible when it
//! is complete. [`Cache::download_tag`] and [`Cache::download_commit`] make a
//! source entry by downloading a version with `git`. [`Cache::manifest_tag`]
//! and [`Cache::manifest_commit`] read the `KnapSaC.toml` files of a version
//! through a manifest entry, as a [`manifest::Manifest`].
//! [`Cache::git_package`] finds a package in a version of a repository, and
//! [`Cache::git_source`] gives its source code (see [`package`]). [`keys`]
//! computes `<repo-key>` and `<package-key>`. [`manage`] lists and removes
//! entries, for `knapsac cache list` and `knapsac cache clean`.
//!
//! The library takes the cache's location from its caller. Only the program
//! reads `KNAPSAC_HOME` and the defaults, with [`location`].

mod download;
#[cfg(test)]
mod download_test;
pub mod keys;
#[cfg(test)]
mod keys_test;
pub mod manage;
#[cfg(test)]
mod manage_test;
pub mod manifest;
#[cfg(test)]
mod manifest_test;
pub mod package;
#[cfg(test)]
mod package_test;

#[cfg(test)]
mod cache_test;

use std::ffi::{OsStr, OsString};
use std::fs::{Metadata, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

use crate::file_access::{self, FileAccessError, HeldLock};
use crate::git::GitError;
use crate::manifest::configuration::PackagePath;
use crate::manifest::identifiers::{Commit, ModuleName, PackageName, RefName};
use crate::output::Output;
pub(crate) use download::check_tag;
use keys::{PackageKey, RepoKey, ShortHash};

/// The format of the cache's layout, which the file `version` holds.
pub const FORMAT: &str = "1";

/// The characters that the cache's location must not contain, besides
/// whitespace: `sac2c` passes the directories of module libraries to the
/// linker without quotes.
const FORBIDDEN: &str = "\"'`\\$;&|<>()*?[]{}!#~";

/// An error of the central cache.
#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    /// The location of the cache is not an absolute path.
    #[error("the location of the cache `{}` is not an absolute path", path.display())]
    NotAbsolute {
        /// The location as it was given.
        path: PathBuf,
    },
    /// The location of the cache contains a character that would break
    /// linking.
    #[error(
        "the location of the cache `{}` contains the character {character:?}, which `sac2c` cannot pass to the linker; set KNAPSAC_HOME to another location",
        path.display()
    )]
    ForbiddenCharacter {
        /// The location as it was given.
        path: PathBuf,
        /// The first character that is not allowed.
        character: char,
    },
    /// `KNAPSAC_HOME` is not an absolute path.
    #[error("KNAPSAC_HOME is `{}`, which is not an absolute path", path.display())]
    HomeNotAbsolute {
        /// The value of `KNAPSAC_HOME`.
        path: PathBuf,
    },
    /// The default location needs the home directory, which is not known.
    #[error("cannot find the home directory for the cache; set KNAPSAC_HOME")]
    NoHomeDirectory,
    /// The cache has another format.
    #[error(
        "the cache `{}` has the format `{found}` instead of `{FORMAT}`, so another version of KnapSaC made it; removing it is safe",
        path.display()
    )]
    WrongFormat {
        /// The cache.
        path: PathBuf,
        /// What its file `version` holds, without the end of the line.
        found: String,
    },
    /// The location of the cache is a directory without `version` that
    /// holds other files than creating a cache makes.
    #[error(
        "{} is not a KnapSaC cache: it has no file `version` and holds other files; set KNAPSAC_HOME to a new or empty directory",
        path.display()
    )]
    NotACache {
        /// The location.
        path: PathBuf,
    },
    /// A lock file cannot be locked.
    #[error("cannot lock `{}`", path.display())]
    Lock {
        /// The lock file.
        path: PathBuf,
        /// The error of the lock.
        #[source]
        source: io::Error,
    },
    /// A tag points to another commit than the one that KnapSaC expects,
    /// such as the commit in `KnapSaC.lock`.
    #[error(
        "the tag `{}` of {} points to {found} instead of {}; `knapsac update {}` accepts the new commit",
        expected.tag, expected.url, expected.commit, expected.package
    )]
    MovedTag {
        /// The tag and the commit that KnapSaC expects.
        expected: Box<ExpectedTag>,
        /// The commit that the tag points to now.
        found: Commit,
    },
    /// A tag no longer exists.
    #[error(
        "the tag `{}` of {}, at {}, no longer exists; `knapsac update {}` chooses another version",
        expected.tag, expected.url, expected.commit, expected.package
    )]
    MissingTag {
        /// The tag and the commit that KnapSaC expects.
        expected: Box<ExpectedTag>,
    },
    /// A fetch of a commit gave another commit.
    #[error("fetching the commit {expected} of {url} gave the commit {found}")]
    OtherCommit {
        /// The repository.
        url: String,
        /// The commit that was asked for.
        expected: Commit,
        /// The commit that was fetched.
        found: Commit,
    },
    /// A part of the path of a `KnapSaC.toml` that KnapSaC reads, the file
    /// itself or a directory on the way, is a symbolic link, a submodule, or
    /// another kind of file than it must be.
    #[error(
        "{part} in {url} at {revision} is {}",
        found.description()
    )]
    NotAllowedOnTheWay {
        /// The repository.
        url: String,
        /// The version.
        revision: Revision,
        /// The part, relative to the root of the repository.
        part: PackagePath,
        /// What the part is.
        found: PartKind,
    },
    /// A package from a Git repository has a dependency that only the
    /// project and its path dependencies may have: a path dependency, or a
    /// dependency on a branch or a commit.
    #[error(
        "{package} in {url} at {revision} {}; only the project and its path dependencies may {}",
        dependency.description(),
        dependency.rule()
    )]
    UnversionedDependency {
        /// The package.
        package: PackageName,
        /// Its repository.
        url: String,
        /// Its version.
        revision: Revision,
        /// Its directory in the repository at this version, with `.` for
        /// the root.
        dir: Box<PackagePath>,
        /// The dependency.
        dependency: Box<Unversioned>,
    },
    /// Running `git` failed.
    #[error(transparent)]
    Git(#[from] GitError),
    /// An operation on the files of the cache failed.
    #[error(transparent)]
    FileAccess(#[from] FileAccessError),
}

/// A tag of a repository, and the commit that KnapSaC expects it to point
/// to, for [`CacheError::MovedTag`] and [`CacheError::MissingTag`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedTag {
    /// The repository.
    pub url: String,
    /// The tag.
    pub tag: RefName,
    /// The commit that KnapSaC expects, such as the one in `KnapSaC.lock`.
    pub commit: Commit,
    /// The package that the version is downloaded for, which the error names
    /// in the command that it suggests.
    pub package: PackageName,
}

/// A version of a repository: a tag and the commit that it should point
/// to, or a commit, as for a dependency on a branch or a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Revision {
    /// A tag, which should point to `commit`.
    Tag {
        /// The tag.
        tag: RefName,
        /// The commit that the tag should point to.
        commit: Commit,
    },
    /// A commit.
    Commit(Commit),
}

impl Revision {
    /// The commit.
    pub fn commit(&self) -> &Commit {
        match self {
            Revision::Tag { commit, .. } | Revision::Commit(commit) => commit,
        }
    }
}

/// The tag with the first 8 digits of its commit, such as
/// `blas-v1.4.0 (3147391d)`, or the full commit.
impl std::fmt::Display for Revision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Revision::Tag { tag, commit } => write!(f, "{tag} ({})", &commit.as_str()[..8]),
            Revision::Commit(commit) => write!(f, "{commit}"),
        }
    }
}

/// What a part of the path of a `KnapSaC.toml` is, when it is not what it
/// must be, for [`CacheError::NotAllowedOnTheWay`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    /// A symbolic link.
    SymbolicLink,
    /// A submodule: in Git, a commit of another repository, and in a source
    /// entry, an empty directory.
    Submodule,
    /// A file, where a directory must be on the way.
    File,
    /// A directory, where the `KnapSaC.toml` must be a file.
    Directory,
    /// Another kind, such as a special file.
    Other,
}

impl PartKind {
    fn description(self) -> &'static str {
        match self {
            PartKind::SymbolicLink => {
                "a symbolic link; KnapSaC does not allow them on the way to a KnapSaC.toml"
            }
            PartKind::Submodule => {
                "a submodule; KnapSaC does not allow them on the way to a KnapSaC.toml"
            }
            PartKind::File => "a file, but must be a directory on the way to a KnapSaC.toml",
            PartKind::Directory => "a directory, but a KnapSaC.toml must be a file",
            PartKind::Other => {
                "neither a file nor a directory, which KnapSaC does not allow on the way to a KnapSaC.toml"
            }
        }
    }
}

/// A dependency that only the project and its path dependencies may have,
/// for [`CacheError::UnversionedDependency`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unversioned {
    /// A path dependency on this package.
    Path(PackageName),
    /// A dependency on this package on a branch.
    Branch(PackageName, RefName),
    /// A dependency on this package at a commit.
    Rev(PackageName, Commit),
}

impl Unversioned {
    fn description(&self) -> String {
        match self {
            Unversioned::Path(name) => format!("has a path dependency on {name}"),
            Unversioned::Branch(name, branch) => {
                format!("depends on {name} on the branch {branch}")
            }
            Unversioned::Rev(name, commit) => format!("depends on {name} at the commit {commit}"),
        }
    }

    fn rule(&self) -> &'static str {
        match self {
            Unversioned::Path(_) => "have path dependencies",
            Unversioned::Branch(..) | Unversioned::Rev(..) => "depend on a branch or a commit",
        }
    }
}

impl CacheError {
    /// The lines that the program prints below the `error:` line, before the
    /// causes: those of a failed `git` command, and nothing for the other
    /// errors.
    pub fn details(&self) -> Vec<&str> {
        match self {
            CacheError::Git(error) => error.details(),
            _ => Vec::new(),
        }
    }
}

/// The location of the cache, for the program: `KNAPSAC_HOME` if it is set,
/// which must be an absolute path, and otherwise `default`.
///
/// ```
/// use std::ffi::OsStr;
/// use std::path::Path;
/// use knapsac::cache::location;
///
/// let default = Some(Path::new("/default").to_path_buf());
/// assert_eq!(location(Some(OsStr::new("/tmp/c")), default.clone()).unwrap(), Path::new("/tmp/c"));
/// assert_eq!(location(None, default).unwrap(), Path::new("/default"));
/// assert!(location(Some(OsStr::new("c")), None).is_err());
/// ```
pub fn location(
    knapsac_home: Option<&OsStr>,
    default: Option<PathBuf>,
) -> Result<PathBuf, CacheError> {
    match knapsac_home {
        Some(home) => {
            let path = PathBuf::from(home);
            if path.is_absolute() {
                Ok(path)
            } else {
                Err(CacheError::HomeNotAbsolute { path })
            }
        }
        None => default.ok_or(CacheError::NoHomeDirectory),
    }
}

/// The default location of the cache on this platform, or `None` if the home
/// directory is needed but `home` is `None`.
///
/// On Linux, this is `$XDG_CACHE_HOME/knapsac`, or `~/.cache/knapsac` if
/// `xdg_cache_home` is not set or not absolute. On macOS, it is
/// `~/Library/Caches/knapsac`.
///
/// ```
/// use std::ffi::OsStr;
/// use std::path::Path;
/// use knapsac::cache::default_location;
///
/// # #[cfg(target_os = "linux")] {
/// let home = Some(Path::new("/home/me"));
/// assert_eq!(
///     default_location(Some(OsStr::new("/xdg")), home).unwrap(),
///     Path::new("/xdg/knapsac"),
/// );
/// assert_eq!(
///     default_location(Some(OsStr::new("xdg")), home).unwrap(),
///     Path::new("/home/me/.cache/knapsac"),
/// );
/// # }
/// ```
pub fn default_location(xdg_cache_home: Option<&OsStr>, home: Option<&Path>) -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return home.map(|home| home.join("Library/Caches/knapsac"));
    }
    match xdg_cache_home.map(Path::new) {
        Some(dir) if dir.is_absolute() => Some(dir.join("knapsac")),
        _ => home.map(|home| home.join(".cache/knapsac")),
    }
}

/// Checks the characters of the cache's location.
fn check_location(path: &Path) -> Result<(), CacheError> {
    if !path.is_absolute() {
        return Err(CacheError::NotAbsolute {
            path: path.to_path_buf(),
        });
    }
    match forbidden_character(path) {
        Some(character) => Err(CacheError::ForbiddenCharacter {
            path: path.to_path_buf(),
            character,
        }),
        None => Ok(()),
    }
}

/// The first character of `path` that `sac2c` cannot pass to the linker:
/// whitespace, or one of the characters that the cache's location must not
/// contain. The project's directory has the same rule (see "Paths" in
/// `doc/design/building-and-running.md`).
pub(crate) fn forbidden_character(path: &Path) -> Option<char> {
    path.to_string_lossy()
        .chars()
        .find(|&c| c.is_whitespace() || FORBIDDEN.contains(c))
}

/// An entry of the cache, which is only visible when it is complete.
///
/// Its path relative to the cache is `<entry>` in the design, such as
/// `src/<repo-key>/<commit>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// `None` for the file `version`, which is made like an entry.
    kind: Option<EntryKind>,
    path: PathBuf,
}

/// The kinds of entries, in the order in which `knapsac cache list` shows
/// the entries with the same last use, and those without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryKind {
    /// `src/<repo-key>/<commit>`.
    Source,
    /// `build/<package-key>/<module>/<build-key>`.
    Build,
    /// `script/<package-key>/<commit>/<identity>`.
    Script,
    /// `manifest/<repo-key>/<commit>`.
    Manifest,
    /// `scan/<package-key>/<commit>/<identity>.toml`.
    Scan,
    /// `index`, the copy of the package index.
    Index,
}

impl EntryKind {
    /// The uses that an entry of this kind records, each in a file next to
    /// it.
    pub fn uses(self) -> &'static [Use] {
        match self {
            EntryKind::Source => &[Use::Used],
            EntryKind::Build | EntryKind::Script => &[Use::Compiled, Use::Ran],
            EntryKind::Manifest | EntryKind::Scan | EntryKind::Index => &[],
        }
    }
}

/// A file next to an entry that records a use of it (see "Layout" in
/// `doc/design/central-cache.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// `src/…/<commit>.used`: a command used the source code.
    Used,
    /// `build/…/<build-key>.compiled` and `script/…/<identity>.compiled`: a
    /// project that needs the module, or a module or executable of the
    /// package, was built.
    Compiled,
    /// `build/…/<build-key>.ran` and `script/…/<identity>.ran`: `knapsac
    /// run` ran a program that uses the module, or a module of the package.
    Ran,
}

impl Use {
    /// The suffix that the name of the file adds to that of the entry.
    fn suffix(self) -> &'static str {
        match self {
            Use::Used => ".used",
            Use::Compiled => ".compiled",
            Use::Ran => ".ran",
        }
    }
}

impl Entry {
    /// A source entry, `src/<repo-key>/<commit>`: the files of a repository
    /// at one commit.
    pub fn source(repo: &RepoKey, commit: &Commit) -> Self {
        Self::new(EntryKind::Source, ["src", repo.as_str(), commit.as_str()])
    }

    /// A manifest entry, `manifest/<repo-key>/<commit>`: the `KnapSaC.toml`
    /// files of a repository at one commit.
    pub fn manifest(repo: &RepoKey, commit: &Commit) -> Self {
        Self::new(
            EntryKind::Manifest,
            ["manifest", repo.as_str(), commit.as_str()],
        )
    }

    /// A scan entry, `scan/<package-key>/<commit>/<identity>.toml`, which is
    /// a file.
    pub fn scan(package: &PackageKey, commit: &Commit, identity: &ShortHash) -> Self {
        Self::new(
            EntryKind::Scan,
            [
                "scan",
                package.as_str(),
                commit.as_str(),
                &format!("{identity}.toml"),
            ],
        )
    }

    /// A build entry, `build/<package-key>/<module>/<build-key>`: one build
    /// of one module.
    pub fn build(package: &PackageKey, module: &ModuleName, build_key: &ShortHash) -> Self {
        Self::new(
            EntryKind::Build,
            [
                "build",
                package.as_str(),
                module.as_str(),
                build_key.as_str(),
            ],
        )
    }

    /// A script entry, `script/<package-key>/<commit>/<identity>`: the
    /// output of a package's build script for one build identity.
    pub fn script(package: &PackageKey, commit: &Commit, identity: &ShortHash) -> Self {
        Self::new(
            EntryKind::Script,
            [
                "script",
                package.as_str(),
                commit.as_str(),
                identity.as_str(),
            ],
        )
    }

    fn new<'a>(kind: EntryKind, parts: impl IntoIterator<Item = &'a str>) -> Self {
        Entry {
            kind: Some(kind),
            path: parts.into_iter().collect(),
        }
    }

    /// The path of the entry relative to the cache.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The uses that this entry records.
    fn uses(&self) -> &'static [Use] {
        self.kind.map_or(&[], EntryKind::uses)
    }
}

/// The paths in `tmp/` in which an entry is made. Each is removed before the
/// entry is made and when making it fails, and only `entry` is kept, by
/// renaming it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmpPaths {
    /// `tmp/<entry>`, which becomes the entry: a directory, or a file for a
    /// scan entry. Its parent exists, it does not.
    pub entry: PathBuf,
    /// `tmp/<entry>.git`, for the repository of a download.
    pub git: PathBuf,
    /// `tmp/<entry>.cwd`, for the working directory of `sac2c`.
    pub cwd: PathBuf,
}

impl TmpPaths {
    fn all(&self) -> [&Path; 3] {
        [&self.entry, &self.git, &self.cwd]
    }
}

/// The central cache, opened by a command. It holds the shared lock on
/// `cache.lock` until it is dropped.
#[derive(Debug)]
pub struct Cache {
    root: PathBuf,
    /// How `cache.lock` is held: exclusively only to remove entries.
    mode: Mode,
    _lock: HeldLock,
}

impl Cache {
    /// Opens the cache at `root`, and creates it with any missing parents if
    /// it does not exist.
    ///
    /// `root` must be absolute, and must not contain whitespace or any of
    /// the characters `` " ' ` \ $ ; & | < > ( ) * ? [ ] { } ! # ~ ``. The
    /// cache's `version` must be [`FORMAT`]. This takes the shared lock on
    /// `cache.lock`, and waits for it while `knapsac cache clean` holds it.
    ///
    /// Only a directory with `version` is a cache, and the cache is only
    /// created in a directory that may become one: one that is empty, or
    /// holds only what creating a cache makes before `version` exists. Any
    /// other directory is [`CacheError::NotACache`], and nothing is created
    /// in it (see "Only a cache is used" in `doc/design/central-cache.md`).
    ///
    /// ```
    /// use knapsac::cache::Cache;
    /// use knapsac::testing::TestDir;
    ///
    /// let dir = TestDir::new();
    /// let cache = Cache::open(&dir.path().join("cache"), &knapsac::testing::no_output()).unwrap();
    /// assert!(cache.root().join("version").is_file());
    /// ```
    pub fn open(root: &Path, output: &Output) -> Result<Cache, CacheError> {
        check_location(root)?;
        if root_kind(root)? == RootKind::Other {
            return Err(CacheError::NotACache {
                path: root.to_path_buf(),
            });
        }
        file_access::create_dir_all(root)?;
        let lock = lock(
            &root.join("cache.lock"),
            Mode::Shared,
            "removes entries from the cache",
            output,
        )?;
        let cache = Cache {
            root: root.to_path_buf(),
            mode: Mode::Shared,
            _lock: lock,
        };
        cache.check_format(output)?;
        Ok(cache)
    }

    /// The location of the cache.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The absolute path of an entry. It exists only once the entry is made.
    pub fn entry_path(&self, entry: &Entry) -> PathBuf {
        self.root.join(entry.path())
    }

    /// The absolute path of the file that records the use `kind` of an entry.
    ///
    /// # Panics
    ///
    /// If the entry's kind does not record this use: only a source entry
    /// records [`Use::Used`], and only a build entry and a script entry
    /// [`Use::Compiled`] and [`Use::Ran`].
    pub fn use_path(&self, entry: &Entry, kind: Use) -> PathBuf {
        if !entry.uses().contains(&kind) {
            match entry.kind {
                Some(entry_kind) => panic!("a {entry_kind:?} entry does not record {kind:?}"),
                None => panic!("`version` does not record {kind:?}"),
            }
        }
        self.root.join(with_suffix(entry.path(), kind.suffix()))
    }

    /// Records a use of an entry, by setting the time of change of its file
    /// for `kind` to now.
    ///
    /// # Panics
    ///
    /// As [`Cache::use_path`].
    pub fn record_use(&self, entry: &Entry, kind: Use) -> Result<(), CacheError> {
        Ok(file_access::touch(&self.use_path(entry, kind))?)
    }

    /// Takes the lock of the copy of the package index,
    /// `locks/index.lock`, which is held until the result is dropped. While
    /// another process holds it, this prints once `Waiting for another
    /// KnapSaC process that downloads the package index`, and waits.
    pub(crate) fn lock_index(&self, output: &Output) -> Result<HeldLock, CacheError> {
        let path = self.root.join("locks/index.lock");
        create_parent(&path)?;
        lock(
            &path,
            Mode::Exclusive,
            "downloads the package index",
            output,
        )
    }

    /// The paths in `tmp/` in which an entry is made.
    pub fn tmp_paths(&self, entry: &Entry) -> TmpPaths {
        let tmp = self.root.join("tmp");
        TmpPaths {
            entry: tmp.join(entry.path()),
            git: tmp.join(with_suffix(entry.path(), ".git")),
            cwd: tmp.join(with_suffix(entry.path(), ".cwd")),
        }
    }

    /// Makes an entry if it does not exist yet, and returns its absolute
    /// path, as in "Making an entry" in `doc/design/central-cache.md`:
    ///
    /// 1. If the entry exists, it is used.
    /// 2. The entry's lock, `locks/<entry>.lock`, is taken. While another
    ///    process holds it, this prints once `Waiting for another KnapSaC
    ///    process that <activity>`, and waits.
    /// 3. If the entry exists now, another process made it, and it is used.
    /// 4. The leftovers `tmp/<entry>`, `tmp/<entry>.git` and
    ///    `tmp/<entry>.cwd` of an interrupted process are removed.
    /// 5. `make` writes the entry into `tmp/<entry>`, with the help of the
    ///    other two paths.
    /// 6. `tmp/<entry>.git` and `tmp/<entry>.cwd` are removed, the files that
    ///    record the entry's use are created, and `tmp/<entry>` is renamed to
    ///    the entry. A source entry is made read-only: everything in it
    ///    before the rename, and its directory after it.
    ///
    /// Removing a path in `tmp/` first gives the owner write permission on
    /// each directory in it, because it may be a read-only source entry.
    /// If `make` or a later part fails, the three paths in `tmp/` are
    /// removed, and no entry is left, unless only the write permission of
    /// the renamed entry's directory could not be removed. `activity` says
    /// what the process that holds the lock does, such as `downloads
    /// numerics 3147391d…`.
    pub fn make_entry<E: From<CacheError>>(
        &self,
        entry: &Entry,
        activity: &str,
        output: &Output,
        make: impl FnOnce(&TmpPaths) -> Result<(), E>,
    ) -> Result<PathBuf, E> {
        let path = self.entry_path(entry);
        if exists(&path)? {
            return Ok(path);
        }
        let lock_path = self
            .root
            .join("locks")
            .join(with_suffix(entry.path(), ".lock"));
        create_parent(&lock_path)?;
        let _lock = lock(&lock_path, Mode::Exclusive, activity, output)?;
        if exists(&path)? {
            return Ok(path);
        }
        let tmp = self.tmp_paths(entry);
        for leftover in tmp.all() {
            remove(leftover)?;
        }
        create_parent(&tmp.entry)?;
        let made = make(&tmp).and_then(|()| Ok(self.complete(entry, &tmp, &path)?));
        if made.is_err() {
            // The error of making the entry is reported, not that of the
            // cleaning up; the next attempt removes what is left.
            for leftover in tmp.all() {
                let _ = remove(leftover);
            }
        }
        made.map(|()| path)
    }

    /// The last part of making an entry: everything in `tmp/` but the entry
    /// is removed, the use files are created, and the entry is renamed.
    fn complete(&self, entry: &Entry, tmp: &TmpPaths, path: &Path) -> Result<(), CacheError> {
        remove(&tmp.git)?;
        remove(&tmp.cwd)?;
        create_parent(path)?;
        let uses: Vec<PathBuf> = entry
            .uses()
            .iter()
            .map(|&kind| self.use_path(entry, kind))
            .collect();
        for use_file in &uses {
            file_access::touch(use_file)?;
        }
        let remove_uses = |error: FileAccessError| -> CacheError {
            for use_file in &uses {
                let _ = file_access::remove_file(use_file);
            }
            error.into()
        };
        // A missing `tmp/<entry>` is left to the rename to report.
        let read_only = entry.kind == Some(EntryKind::Source)
            && metadata_if_exists(&tmp.entry)?.is_some_and(|metadata| metadata.is_dir());
        if read_only {
            // The directory itself stays writable until the rename, which
            // needs it on Linux to change its `..`.
            file_access::remove_write_permission_inside(&tmp.entry).map_err(remove_uses)?;
        }
        file_access::rename(&tmp.entry, path).map_err(remove_uses)?;
        if read_only {
            file_access::remove_write_permission(path)?;
        }
        Ok(())
    }

    /// Checks the cache's `version`, and writes it first if it is missing.
    /// The file is made like an entry, so that another process never reads it
    /// half written.
    fn check_format(&self, output: &Output) -> Result<(), CacheError> {
        let version = Entry {
            kind: None,
            path: PathBuf::from("version"),
        };
        self.make_entry(
            &version,
            "creates the cache",
            output,
            |tmp: &TmpPaths| -> Result<(), CacheError> {
                Ok(file_access::write_synced(
                    &tmp.entry,
                    format!("{FORMAT}\n"),
                )?)
            },
        )?;
        self.check_version()
    }

    /// Checks that the cache's `version` holds [`FORMAT`].
    fn check_version(&self) -> Result<(), CacheError> {
        let contents = file_access::read(&self.root.join("version"))?;
        let found = String::from_utf8_lossy(&contents);
        let found = found.strip_suffix('\n').unwrap_or(&found);
        if found == FORMAT {
            Ok(())
        } else {
            Err(CacheError::WrongFormat {
                path: self.root.clone(),
                found: found.to_string(),
            })
        }
    }
}

/// What the location of the cache is (see "Only a cache is used" in
/// `doc/design/central-cache.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RootKind {
    /// A directory with `version`.
    Cache,
    /// Missing, or a directory that may become a cache: empty, or with only
    /// `cache.lock`, `locks/` with only `version.lock`, and `tmp/` with only
    /// `version`.
    MayBecomeCache,
    /// Any other directory.
    Other,
}

/// Finds out what the location of the cache is, without creating or
/// changing anything. Symbolic links in it are not followed, except for the
/// location itself.
fn root_kind(root: &Path) -> Result<RootKind, CacheError> {
    if none_if_missing(file_access::metadata(root))?.is_none() {
        return Ok(RootKind::MayBecomeCache);
    }
    if exists(&root.join("version"))? {
        return Ok(RootKind::Cache);
    }
    let may_become_cache = holds_only(root, |path, name, metadata| match name {
        "cache.lock" => Ok(metadata.is_file()),
        "locks" => Ok(metadata.is_dir() && holds_only_file(path, "version.lock")?),
        "tmp" => Ok(metadata.is_dir() && holds_only_file(path, "version")?),
        _ => Ok(false),
    })?;
    Ok(if may_become_cache {
        RootKind::MayBecomeCache
    } else {
        RootKind::Other
    })
}

/// Whether `allowed` holds for each path in the directory `dir`, given its
/// path, its name and its metadata without following a symbolic link. A
/// name that is not UTF-8 is not allowed, and a path that is gone since the
/// directory was read is left out.
fn holds_only(
    dir: &Path,
    allowed: impl Fn(&Path, &str, &Metadata) -> Result<bool, CacheError>,
) -> Result<bool, CacheError> {
    for path in file_access::read_dir(dir)? {
        let Some(metadata) = metadata_if_exists(&path)? else {
            continue;
        };
        match path.file_name().and_then(OsStr::to_str) {
            Some(name) if allowed(&path, name, &metadata)? => {}
            _ => return Ok(false),
        }
    }
    Ok(true)
}

/// Whether the directory `dir` holds nothing, or only the file `name`.
fn holds_only_file(dir: &Path, name: &str) -> Result<bool, CacheError> {
    holds_only(dir, |_, found, metadata| {
        Ok(found == name && metadata.is_file())
    })
}

/// How a lock is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Shared,
    Exclusive,
}

/// Opens and locks a lock file. While another process holds a lock that
/// conflicts, this prints once `Waiting for another KnapSaC process that
/// <activity>`, and waits without a time limit. The lock is held until the
/// result is dropped.
fn lock(path: &Path, mode: Mode, activity: &str, output: &Output) -> Result<HeldLock, CacheError> {
    let file = file_access::open_lock_file(path)?;
    let lock_error = |source| CacheError::Lock {
        path: path.to_path_buf(),
        source,
    };
    let attempt = match mode {
        Mode::Shared => file.try_lock_shared(),
        Mode::Exclusive => file.try_lock(),
    };
    match attempt {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            output.status(
                "Waiting",
                format!("for another KnapSaC process that {activity}"),
            );
            match mode {
                Mode::Shared => file.lock_shared(),
                Mode::Exclusive => file.lock(),
            }
            .map_err(lock_error)?;
        }
        Err(TryLockError::Error(source)) => return Err(lock_error(source)),
    }
    Ok(HeldLock::new(file))
}

/// Whether a path exists, without following a symbolic link.
fn exists(path: &Path) -> Result<bool, CacheError> {
    Ok(metadata_if_exists(path)?.is_some())
}

/// The metadata of a path without following a symbolic link, or `None` if
/// it does not exist.
fn metadata_if_exists(path: &Path) -> Result<Option<Metadata>, CacheError> {
    none_if_missing(file_access::symlink_metadata(path))
}

/// The result of reading the metadata of a path, with `None` if the path
/// does not exist.
fn none_if_missing(
    result: Result<Metadata, FileAccessError>,
) -> Result<Option<Metadata>, CacheError> {
    match result {
        Ok(metadata) => Ok(Some(metadata)),
        Err(FileAccessError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
            Ok(None)
        }
        Err(error) => Err(error.into()),
    }
}

/// Removes a file or a directory with its contents, if it exists. The owner
/// first gets write permission on each directory in it, without following
/// symbolic links, because it may be a read-only source entry (see "Making an
/// entry" in `doc/design/central-cache.md`).
fn remove(path: &Path) -> Result<(), CacheError> {
    match metadata_if_exists(path)? {
        Some(metadata) if metadata.is_dir() => {
            file_access::add_owner_write_permission_to_dirs(path)?;
            Ok(file_access::remove_dir_all(path)?)
        }
        Some(_) => Ok(file_access::remove_file(path)?),
        None => Ok(()),
    }
}

/// A path with `suffix` added to its last part.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut path = OsString::from(path.as_os_str());
    path.push(suffix);
    PathBuf::from(path)
}

/// Creates the parent directory of a path, with its missing parents.
fn create_parent(path: &Path) -> Result<(), CacheError> {
    match path.parent() {
        Some(parent) => Ok(file_access::create_dir_all(parent)?),
        None => Ok(()),
    }
}
