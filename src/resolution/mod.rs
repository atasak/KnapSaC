//! Version resolution (see "Choosing versions" in
//! `doc/design/versions-and-lock-file.md`): choosing one version of each
//! package that the project needs.
//!
//! [`tags`] finds the versions of a package from the tags of its
//! repository, and finds a version that is tried through its manifest entry,
//! skipping the tags that are not versions of the package. [`choice`]
//! chooses the versions with `pubgrub`. [`locking`] keeps `KnapSaC.lock` up
//! to date, and chooses again only when it no longer fits. [`modules`]
//! checks, on every build,
//! that the packages in the build have no modules with the same name, and
//! none with the name of a module that `sac2c` finds itself.

pub mod choice;
#[cfg(test)]
mod choice_test;
pub mod locking;
#[cfg(test)]
mod locking_test;
pub mod modules;
#[cfg(test)]
mod modules_test;
pub mod tags;
#[cfg(test)]
mod tags_test;

use pubgrub::DerivationTree;
use semver::{Version, VersionReq};

use crate::cache::CacheError;
use crate::cache::package::NotInVersion;
use crate::git::{GitError, Tag};
use crate::index::IndexError;
use crate::manifest::identifiers::{Commit, ModuleName, PackageName};
use crate::manifest::lock_file::LockFileError;
use crate::project::dependency::DependencyError;
use crate::project::library::LibraryError;

/// An error of version resolution.
#[derive(Debug, thiserror::Error)]
pub enum ResolutionError {
    /// Two tags give one version of one package, on different commits.
    #[error("two tags give version {version} of {name} in {url}")]
    TwoTags {
        /// The repository.
        url: String,
        /// The package.
        name: PackageName,
        /// The version.
        version: Box<Version>,
        /// The tag `v<version>`, of the package in the root.
        root: Box<Tag>,
        /// The tag `<name>-v<version>`.
        named: Box<Tag>,
        /// The lines below the `error:` line.
        details: Vec<String>,
    },
    /// No choice of versions fits all requirements (see "No version fits"
    /// in `doc/design/versions-and-lock-file.md`).
    #[error("no version of {name} fits all requirements")]
    Conflict {
        /// The package whose requirements conflict.
        name: PackageName,
        /// The lines below the `error:` line: the requirements involved,
        /// and the conclusion.
        details: Vec<String>,
        /// Why, from `pubgrub`, with the sets without versions merged into
        /// the requirements.
        tree: Box<DerivationTree<choice::PackageId, choice::VersionSet, String>>,
    },
    /// No known version of a package fits a requirement (see "No known
    /// version fits" in `doc/design/versions-and-lock-file.md`).
    #[error("no version of {name} fits {requirement}")]
    NoKnownVersion {
        /// The package.
        name: PackageName,
        /// The requirement, such as `^0.5`.
        requirement: String,
        /// The lines below the `error:` line: the chains that require it,
        /// the versions that exist, and those that fit but were skipped.
        details: Vec<String>,
    },
    /// The result has two sources for one name.
    #[error("two sources for package {name}")]
    TwoSources {
        /// The name.
        name: PackageName,
        /// The lines below the `error:` line: each source, with the chain
        /// of packages that declares it, and the suggestion.
        details: Vec<String>,
    },
    /// A dependency from the package index on a name that the index does
    /// not list (see "A package that is not in the index" in
    /// `doc/design/package-index.md`).
    #[error("package {name} is not in the package index ({location})")]
    NotInIndex {
        /// The name.
        name: PackageName,
        /// The location of the index.
        location: String,
        /// The lines below the `error:` line: the package that depends on
        /// it, and how to give its URL instead.
        details: Vec<String>,
    },
    /// With `--locked`, the index gives another URL for a locked package
    /// than the lock file (see "When the lock file changes" in
    /// `doc/design/versions-and-lock-file.md`).
    #[error("the index gives a new URL for {name}, and --locked does not allow writing it")]
    NewUrlLocked {
        /// The package.
        name: PackageName,
        /// The lines below the `error:` line: both URLs, and the
        /// suggestion.
        details: Vec<String>,
    },
    /// The commit of a dependency on a branch or a commit does not contain
    /// the package, or its `KnapSaC.toml` is not valid.
    #[error("{url} at {commit} does not give the package {name}: {reason}")]
    NotInCommit {
        /// The package.
        name: PackageName,
        /// The repository.
        url: String,
        /// The commit.
        commit: Commit,
        /// Why.
        reason: Box<NotInVersion>,
    },
    /// Two or more packages in one build contain a module with the same
    /// name, compared without case (see "A module in two packages" in
    /// `doc/design/versions-and-lock-file.md`).
    #[error("{}", modules::clash_heading(module, also, *packages))]
    ModuleClash {
        /// The module's name, in the first package.
        module: ModuleName,
        /// The other forms of the name, such as `FFT` for `Fft`.
        also: Vec<ModuleName>,
        /// How many packages contain it.
        packages: usize,
        /// The lines below the `error:` line: each package with its file and
        /// its chain, and the suggestions.
        details: Vec<String>,
    },
    /// A module of a package in the build, also of the project, has the
    /// name of a module that `sac2c` finds itself, compared without case (see
    /// "A module that `sac2c` finds itself" in
    /// `doc/design/versions-and-lock-file.md`).
    #[error("module {module} in package {package} is also found by sac2c")]
    FoundBySac2c {
        /// The package's module.
        module: ModuleName,
        /// The package.
        package: PackageName,
        /// The lines below the `error:` line: the package with its file and
        /// its chain, what `sac2c` would load, and the suggestion.
        details: Vec<String>,
    },
    /// A dependency on a package without a library (see "`[dependencies]`"
    /// in `doc/design/configuration-file.md`).
    #[error("{package} has no library, so it cannot be a dependency")]
    NoLibrary {
        /// The package, with its version if it has one.
        package: String,
        /// The lines below the `error:` line: the chain of packages that
        /// depends on it.
        details: Vec<String>,
    },
    /// `--locked` without a lock file (see "When the lock file changes" in
    /// `doc/design/versions-and-lock-file.md`).
    #[error("there is no KnapSaC.lock, and --locked does not allow writing one")]
    NoLockFile,
    /// `--locked` with a lock file that no longer fits.
    #[error("KnapSaC.lock no longer fits, and --locked does not allow changing it")]
    LockedDoesNotFit {
        /// The lines below the `error:` line: what does not fit, and the
        /// suggestion.
        details: Vec<String>,
    },
    /// A name given to `knapsac update` is not a package in the build (see
    /// "`knapsac update`" in `doc/design/versions-and-lock-file.md`).
    #[error("{name} is not a package in the build of {project}")]
    NotInBuild {
        /// The name.
        name: PackageName,
        /// The project.
        project: PackageName,
    },
    /// `KnapSaC.lock` cannot be read or written.
    #[error(transparent)]
    LockFile(Box<LockFileError>),
    /// The modules of a package in the build cannot be found.
    #[error(transparent)]
    Library(Box<LibraryError>),
    /// An error of a path dependency.
    #[error(transparent)]
    Dependency(Box<DependencyError>),
    /// An error of the central cache, such as one of reading a manifest
    /// entry.
    #[error(transparent)]
    Cache(#[from] CacheError),
    /// Running `git` failed, such as listing the tags of a repository.
    #[error(transparent)]
    Git(#[from] GitError),
    /// The package index cannot be read.
    #[error(transparent)]
    Index(Box<IndexError>),
}

impl ResolutionError {
    /// The lines that the program prints below the `error:` line, before the
    /// causes.
    pub fn details(&self) -> Vec<&str> {
        match self {
            ResolutionError::TwoTags { details, .. }
            | ResolutionError::Conflict { details, .. }
            | ResolutionError::NoKnownVersion { details, .. }
            | ResolutionError::TwoSources { details, .. }
            | ResolutionError::ModuleClash { details, .. }
            | ResolutionError::FoundBySac2c { details, .. }
            | ResolutionError::NoLibrary { details, .. }
            | ResolutionError::NotInIndex { details, .. }
            | ResolutionError::NewUrlLocked { details, .. }
            | ResolutionError::LockedDoesNotFit { details } => {
                details.iter().map(String::as_str).collect()
            }
            ResolutionError::NoLockFile => {
                vec!["Run `knapsac build` without --locked, and add KnapSaC.lock to Git."]
            }
            ResolutionError::LockFile(error) => error.details(),
            ResolutionError::Cache(error) => error.details(),
            ResolutionError::Git(error) => error.details(),
            ResolutionError::NotInCommit { .. }
            | ResolutionError::NotInBuild { .. }
            | ResolutionError::Library(_)
            | ResolutionError::Index(_)
            | ResolutionError::Dependency(_) => Vec::new(),
        }
    }
}

/// The error for a dependency from the index on `name`, which the index at
/// `location` does not list, with the requirement `requirement`, of
/// `depender`, such as `matrix` or `solvers 1.0.0`.
pub(crate) fn not_in_index(
    name: &PackageName,
    location: String,
    depender: &str,
    requirement: &VersionReq,
) -> ResolutionError {
    let text = requirement.to_string();
    // `^0.3` is written as `0.3` in `KnapSaC.toml`.
    let written = match text.strip_prefix('^') {
        Some(rest) if !rest.contains(',') => rest.to_string(),
        _ => text.clone(),
    };
    ResolutionError::NotInIndex {
        name: name.clone(),
        location,
        details: vec![
            format!("{depender} depends on {name} {text}"),
            "To use a package from a Git repository, give its URL:".to_string(),
            format!("  {name} = {{ git = \"https://…\", version = \"{written}\" }}"),
        ],
    }
}

/// The error of `--locked` when the index gives the URL `index` for the
/// package `name`, which the lock file has at `locked`.
pub(crate) fn new_url_locked(name: &PackageName, locked: &str, index: &str) -> ResolutionError {
    ResolutionError::NewUrlLocked {
        name: name.clone(),
        details: vec![
            format!("KnapSaC.lock:  {locked}"),
            format!("the index:     {index}"),
            format!("Run `knapsac update {name}` to use the new URL."),
        ],
    }
}
