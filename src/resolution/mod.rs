//! Version resolution (see "Choosing versions" in
//! `doc/design/versions-and-lock-file.md`): choosing one version of each
//! package that the project needs.
//!
//! [`tags`] finds the versions of a package from the tags of its
//! repository, and finds a version that is tried through its manifest entry,
//! skipping the tags that are not versions of the package.

pub mod tags;
#[cfg(test)]
mod tags_test;

use semver::Version;

use crate::cache::CacheError;
use crate::git::{GitError, Tag};
use crate::manifest::identifiers::PackageName;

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
    /// An error of the central cache, such as one of reading a manifest
    /// entry.
    #[error(transparent)]
    Cache(#[from] CacheError),
    /// Running `git` failed, such as listing the tags of a repository.
    #[error(transparent)]
    Git(#[from] GitError),
}

impl ResolutionError {
    /// The lines that the program prints below the `error:` line, before the
    /// causes.
    pub fn details(&self) -> Vec<&str> {
        match self {
            ResolutionError::TwoTags { details, .. } => {
                details.iter().map(String::as_str).collect()
            }
            ResolutionError::Cache(error) => error.details(),
            ResolutionError::Git(error) => error.details(),
        }
    }
}
