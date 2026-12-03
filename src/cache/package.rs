//! Finding a package in a version of a Git repository, and its source code
//! (see "`[packages]`" and "`[dependencies]`" in
//! `doc/design/configuration-file.md`).
//!
//! [`Cache::git_package`] reads the root `KnapSaC.toml` of a version, finds
//! the package in the root or in a directory that the root's `[packages]`
//! lists, and checks that it depends only on versions.
//! [`Cache::git_source`] downloads the version and returns the package's
//! directory in the source entry, `src/<repo-key>/<commit>/<dir>`.

use std::fmt;
use std::path::{Path, PathBuf};

use super::keys::RepoKey;
use super::manifest::{Manifest, ManifestFile, root_dir};
use super::{Cache, CacheError, Entry, Revision, Unversioned, Use};
use crate::git::Git;
use crate::manifest::configuration::{
    Configuration, ConfigurationError, Dependency, FILE_NAME, GitReference, Package, PackagePath,
};
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::PackageName;
use crate::output::Output;

/// What [`Cache::git_package`] finds in a version of a repository.
#[derive(Debug)]
pub enum Lookup {
    /// The version contains the package.
    Found(Box<GitPackage>),
    /// The version does not contain the package, or its `KnapSaC.toml` is
    /// not valid. A release is then skipped with a warning or without one
    /// (see "Versions are tags" in `doc/design/versions-and-lock-file.md`).
    NotInVersion(NotInVersion),
}

/// A package in a version of a Git repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitPackage {
    /// The repository.
    pub url: GitUrl,
    /// The version.
    pub revision: Revision,
    /// The package's directory in the repository at this version, with `.`
    /// for the root.
    pub dir: PackagePath,
    /// The package, from its `KnapSaC.toml`.
    pub package: Package,
}

/// Why a version of a repository does not contain a package.
#[derive(Debug)]
pub enum NotInVersion {
    /// The root has no `KnapSaC.toml`.
    NoRootFile,
    /// The root `KnapSaC.toml` is not valid.
    RootNotValid(Invalid),
    /// The root `KnapSaC.toml` has no `[package]` with this name, and its
    /// `[packages]` does not list it.
    NotListed(PackageName),
    /// The directory that `[packages]` lists has no `KnapSaC.toml`.
    NoFile(PackagePath),
    /// The `KnapSaC.toml` in the directory that `[packages]` lists is not
    /// valid.
    NotValid(PackagePath, Invalid),
    /// The `KnapSaC.toml` in the directory that `[packages]` lists is not
    /// that of the package.
    OtherName {
        /// The directory.
        dir: PackagePath,
        /// The package that `[packages]` lists there.
        name: PackageName,
        /// The name in the directory's `[package]`, or `None` if it has none.
        found: Option<PackageName>,
    },
}

/// Why a `KnapSaC.toml` is not valid.
#[derive(Debug)]
pub enum Invalid {
    /// It is not UTF-8.
    NotUtf8,
    /// It breaks the rules of the configuration file.
    Configuration(Box<ConfigurationError>),
}

/// The reason, for the warning that skips a release, such as `the root
/// KnapSaC.toml does not list fft2d`.
impl fmt::Display for NotInVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NotInVersion::NoRootFile => write!(f, "the root has no {FILE_NAME}"),
            NotInVersion::RootNotValid(invalid) => {
                write!(f, "the root {FILE_NAME} is not valid: {invalid}")
            }
            NotInVersion::NotListed(name) => write!(f, "the root {FILE_NAME} does not list {name}"),
            NotInVersion::NoFile(dir) => write!(f, "{dir} has no {FILE_NAME}"),
            NotInVersion::NotValid(dir, invalid) => {
                write!(f, "the {FILE_NAME} in {dir} is not valid: {invalid}")
            }
            NotInVersion::OtherName {
                dir,
                name,
                found: Some(found),
            } => write!(f, "the {FILE_NAME} in {dir} is that of {found}, not {name}"),
            NotInVersion::OtherName {
                dir,
                name,
                found: None,
            } => write!(
                f,
                "the {FILE_NAME} in {dir} has no [package], so it is not {name}"
            ),
        }
    }
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Invalid::NotUtf8 => write!(f, "it is not UTF-8"),
            Invalid::Configuration(error) => {
                write!(f, "{error}")?;
                if let ConfigurationError::Invalid { problem, .. } = &**error {
                    write!(f, ": {problem}")?;
                }
                Ok(())
            }
        }
    }
}

impl Cache {
    /// Finds the package `name` in the repository at `url` at `revision`,
    /// through [`Cache::manifest_tag`] or [`Cache::manifest_commit`], as
    /// "`[packages]`" in `doc/design/configuration-file.md` describes: in
    /// the root if the root's `[package]` is called `name`, else in the
    /// directory that the root's `[packages]` lists for `name`, whose
    /// `[package]` must be called `name`.
    ///
    /// A package that the version does not contain, or whose `KnapSaC.toml`
    /// is not valid, is [`Lookup::NotInVersion`]. A package that has a path
    /// dependency or a dependency on a branch or a commit is
    /// [`CacheError::UnversionedDependency`], because only the project and
    /// its path dependencies may have them. The errors of reading the files,
    /// such as [`CacheError::NotAllowedOnTheWay`], are those of
    /// [`Cache::manifest_tag`].
    ///
    /// ```
    /// use knapsac::cache::{Cache, Revision};
    /// use knapsac::cache::package::Lookup;
    /// use knapsac::git::Git;
    /// use knapsac::manifest::git_url::GitUrl;
    /// use knapsac::manifest::identifiers::PackageName;
    /// use knapsac::testing::{TestDir, no_output};
    ///
    /// let dir = TestDir::new();
    /// let remote = dir.bare_remote("remote", &[
    ///     ("KnapSaC.toml", "[packages]\nfft = \"libs/fft\"\n"),
    ///     ("libs/fft/KnapSaC.toml", "[package]\nname = \"fft\"\n\n[library]\ndirs = \"src\"\n"),
    /// ]);
    /// dir.tag(&remote, "fft-v1.0.0", false);
    /// let output = no_output();
    /// let git = Git::new(&output);
    /// let url = GitUrl::new(remote.to_str().unwrap()).unwrap();
    /// let tag = git.list_tags(&url).unwrap().remove(0);
    /// let revision = Revision::Tag { tag: tag.name, commit: tag.commit };
    /// let cache = Cache::open(&dir.path().join("cache"), &output).unwrap();
    /// let fft = PackageName::new("fft").unwrap();
    /// let Lookup::Found(package) = cache.git_package(&git, &url, &revision, &fft, &output).unwrap()
    /// else {
    ///     panic!("fft is in the version");
    /// };
    /// assert_eq!(package.dir.as_str(), "libs/fft");
    /// let source = cache.git_source(&git, &package, &output).unwrap();
    /// assert!(source.ends_with("libs/fft"));
    /// assert!(source.join("KnapSaC.toml").is_file());
    /// ```
    pub fn git_package(
        &self,
        git: &Git,
        url: &GitUrl,
        revision: &Revision,
        name: &PackageName,
        output: &Output,
    ) -> Result<Lookup, CacheError> {
        let manifest = match revision {
            Revision::Tag { tag, commit } => {
                self.manifest_tag(git, url, tag, commit, name, output)?
            }
            Revision::Commit(commit) => self.manifest_commit(git, url, commit, output)?,
        };
        let (dir, package) = match find(&manifest, name) {
            Ok(found) => found,
            Err(reason) => return Ok(Lookup::NotInVersion(reason)),
        };
        if let Some(dependency) = unversioned(&package) {
            return Err(CacheError::UnversionedDependency {
                package: name.clone(),
                url: url.to_string(),
                revision: revision.clone(),
                dir: Box::new(dir),
                dependency: Box::new(dependency),
            });
        }
        Ok(Lookup::Found(Box::new(GitPackage {
            url: url.clone(),
            revision: revision.clone(),
            dir,
            package,
        })))
    }

    /// Makes the source entry of the version of `package`, as
    /// [`Cache::download_tag`] or [`Cache::download_commit`] does, records
    /// its use, and returns the package's source code: the absolute path of
    /// `src/<repo-key>/<commit>/<dir>`.
    pub fn git_source(
        &self,
        git: &Git,
        package: &GitPackage,
        output: &Output,
    ) -> Result<PathBuf, CacheError> {
        let url = &package.url;
        let entry = match &package.revision {
            Revision::Tag { tag, commit } => {
                self.download_tag(git, url, tag, commit, &package.package.name, output)?
            }
            Revision::Commit(commit) => self.download_commit(git, url, commit, output)?,
        };
        let source = Entry::source(&RepoKey::new(url), package.revision.commit());
        self.record_use(&source, Use::Used)?;
        Ok(package.dir.in_dir(&entry))
    }
}

/// Finds the package `name` in `manifest`, with its directory.
fn find(manifest: &Manifest, name: &PackageName) -> Result<(PackagePath, Package), NotInVersion> {
    let root = root_dir();
    let root_configuration = match parse(manifest.root(), &root) {
        Parsed::Missing => return Err(NotInVersion::NoRootFile),
        Parsed::Invalid(invalid) => return Err(NotInVersion::RootNotValid(invalid)),
        Parsed::Valid(configuration) => configuration,
    };
    if let Some(package) = root_configuration.package
        && package.name == *name
    {
        return Ok((root, package));
    }
    let Some(dir) = root_configuration.packages.get(name) else {
        return Err(NotInVersion::NotListed(name.clone()));
    };
    let file = manifest
        .file(dir)
        .expect("a manifest holds each directory that the root lists");
    match parse(file, dir) {
        Parsed::Missing => Err(NotInVersion::NoFile(dir.clone())),
        Parsed::Invalid(invalid) => Err(NotInVersion::NotValid(dir.clone(), invalid)),
        Parsed::Valid(configuration) => match configuration.package {
            Some(package) if package.name == *name => Ok((dir.clone(), package)),
            other => Err(NotInVersion::OtherName {
                dir: dir.clone(),
                name: name.clone(),
                found: other.map(|package| package.name),
            }),
        },
    }
}

/// A `KnapSaC.toml` of a manifest, parsed.
enum Parsed {
    Missing,
    Invalid(Invalid),
    Valid(Configuration),
}

/// Parses the `KnapSaC.toml` in `dir`.
fn parse(file: &ManifestFile, dir: &PackagePath) -> Parsed {
    let ManifestFile::Contents(contents) = file else {
        return Parsed::Missing;
    };
    let Ok(text) = std::str::from_utf8(contents) else {
        return Parsed::Invalid(Invalid::NotUtf8);
    };
    let path = dir.join(FILE_NAME);
    match Configuration::parse(text, Path::new(path.as_str())) {
        Ok(configuration) => Parsed::Valid(configuration),
        Err(error) => Parsed::Invalid(Invalid::Configuration(Box::new(error))),
    }
}

/// The first dependency of `package` that only the project and its path
/// dependencies may have, if any.
fn unversioned(package: &Package) -> Option<Unversioned> {
    package
        .dependencies
        .iter()
        .find_map(|(name, dependency)| match dependency {
            Dependency::RelativePath(_) | Dependency::AbsolutePath(_) => {
                Some(Unversioned::Path(name.clone()))
            }
            Dependency::Git {
                reference: GitReference::Branch(branch),
                ..
            } => Some(Unversioned::Branch(name.clone(), branch.clone())),
            Dependency::Git {
                reference: GitReference::Rev(commit),
                ..
            } => Some(Unversioned::Rev(name.clone(), commit.clone())),
            Dependency::Index { .. }
            | Dependency::Git {
                reference: GitReference::Version(_),
                ..
            } => None,
        })
}
