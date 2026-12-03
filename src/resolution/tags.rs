//! The versions of a package from the tags of its repository (see "Versions
//! are tags" in `doc/design/versions-and-lock-file.md`).
//!
//! [`tag_version`] reads the version of a tag in either form.
//! [`Releases::versions`] lists the versions of a package, from the tags of
//! its repository, which it lists once per command.
//! [`Releases::try_version`] finds a version that is tried through its
//! manifest entry, and skips it with a warning if it is not a valid version
//! of the package. Each tag is warned about at most once, and the result of
//! each version is kept for the whole command.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use semver::Version;

use super::ResolutionError;
use crate::cache::keys::normalized_url;
use crate::cache::package::{GitPackage, Lookup, NotInVersion};
use crate::cache::{Cache, CacheError, Revision, Unversioned};
use crate::git::{Git, Tag};
use crate::manifest::configuration::{FILE_NAME, PackagePath};
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::{PackageName, RefName};
use crate::output::Output;

/// The form of a tag that gives a version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagForm {
    /// `<name>-v<version>`, for the package `<name>` wherever it is in the
    /// repository.
    Named,
    /// `v<version>`, for the package in the root of the repository.
    Root,
}

/// The version that the tag `tag` gives for the package `name`, with the
/// form of the tag, or `None` if it gives none, such as `1.2.3`, `v1.2` and
/// a version with build metadata.
///
/// ```
/// use knapsac::manifest::identifiers::PackageName;
/// use knapsac::resolution::tags::{TagForm, tag_version};
///
/// let fft = PackageName::new("fft").unwrap();
/// let (form, version) = tag_version("fft-v1.2.3", &fft).unwrap();
/// assert_eq!((form, version.to_string()), (TagForm::Named, "1.2.3".to_string()));
/// assert_eq!(tag_version("v1.2.3", &fft).unwrap().0, TagForm::Root);
/// assert_eq!(tag_version("blas-v1.2.3", &fft), None);
/// assert_eq!(tag_version("v1.2.3+linux", &fft), None);
/// ```
pub fn tag_version(tag: &str, name: &PackageName) -> Option<(TagForm, Version)> {
    let named = tag
        .strip_prefix(name.as_str())
        .and_then(|rest| rest.strip_prefix("-v"));
    let (form, text) = match named {
        Some(text) => (TagForm::Named, text),
        None => (TagForm::Root, tag.strip_prefix('v')?),
    };
    let version = Version::parse(text).ok()?;
    version.build.is_empty().then_some((form, version))
}

/// The tags that give one version of a package.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VersionTags {
    /// The tag `<name>-v<version>`.
    pub named: Option<Tag>,
    /// The tag `v<version>`.
    pub root: Option<Tag>,
}

/// A version of a package in a repository: its normalized URL, the
/// package's name and the version.
type VersionKey = (String, PackageName, Version);

/// The versions of the packages from Git, for one command.
///
/// It lists the tags of each repository once, warns about each tag that it
/// skips at most once, and keeps the result of each version that it tries.
pub struct Releases<'a> {
    git: &'a Git<'a>,
    cache: &'a Cache,
    output: &'a Output,
    /// The tags of each repository, by normalized URL.
    tags: RefCell<HashMap<String, Rc<[Tag]>>>,
    /// The tags that were warned about, by normalized URL.
    warned: RefCell<BTreeSet<(String, RefName)>>,
    /// The versions that were tried, by normalized URL, package and version:
    /// the package, or `None` for a skipped version.
    tried: RefCell<HashMap<VersionKey, Option<Rc<GitPackage>>>>,
}

impl<'a> Releases<'a> {
    /// No repositories listed and no versions tried yet.
    pub fn new(git: &'a Git<'a>, cache: &'a Cache, output: &'a Output) -> Self {
        Releases {
            git,
            cache,
            output,
            tags: RefCell::default(),
            warned: RefCell::default(),
            tried: RefCell::default(),
        }
    }

    /// The versions of the package `name` in the repository at `url`, with
    /// their tags, from `git ls-remote --tags`, which runs once per
    /// repository.
    ///
    /// A version is only known here: whether the package is in its commit
    /// is found when it is tried, with [`Releases::try_version`].
    ///
    /// ```
    /// use knapsac::cache::Cache;
    /// use knapsac::git::Git;
    /// use knapsac::manifest::git_url::GitUrl;
    /// use knapsac::manifest::identifiers::PackageName;
    /// use knapsac::resolution::tags::Releases;
    /// use knapsac::testing::{TestDir, no_output};
    ///
    /// let dir = TestDir::new();
    /// let remote = dir.bare_remote("remote", &[("KnapSaC.toml", "[package]\nname = \"fft\"\n")]);
    /// dir.tag(&remote, "v1.0.0", false);
    /// dir.tag(&remote, "fft-v1.1.0", false);
    /// dir.tag(&remote, "1.2.0", false);
    /// let output = no_output();
    /// let git = Git::new(&output);
    /// let cache = Cache::open(&dir.path().join("cache"), &output).unwrap();
    /// let releases = Releases::new(&git, &cache, &output);
    /// let url = GitUrl::new(remote.to_str().unwrap()).unwrap();
    /// let fft = PackageName::new("fft").unwrap();
    /// let versions = releases.versions(&url, &fft).unwrap();
    /// let versions: Vec<String> = versions.keys().map(|version| version.to_string()).collect();
    /// assert_eq!(versions, ["1.0.0", "1.1.0"]);
    /// ```
    pub fn versions(
        &self,
        url: &GitUrl,
        name: &PackageName,
    ) -> Result<BTreeMap<Version, VersionTags>, ResolutionError> {
        let mut versions: BTreeMap<Version, VersionTags> = BTreeMap::new();
        for tag in self.tags(url)?.iter() {
            if let Some((form, version)) = tag_version(tag.name.as_str(), name) {
                let tags = versions.entry(version).or_default();
                match form {
                    TagForm::Named => tags.named = Some(tag.clone()),
                    TagForm::Root => tags.root = Some(tag.clone()),
                }
            }
        }
        Ok(versions)
    }

    /// Tries the version `version` of the package `name` in the repository
    /// at `url`: finds the package through the manifest entry of the
    /// version's commit, or returns `None` if the version is skipped.
    ///
    /// The version is skipped if it is not one of [`Releases::versions`], or
    /// if no tag of it is a valid version of the package (see "Versions are
    /// tags" in `doc/design/versions-and-lock-file.md`). A tag
    /// `<name>-v<version>` is skipped with a warning. A tag `v<version>` is
    /// skipped without one if the root `KnapSaC.toml` is not that of the
    /// package, but with one if it is missing or not valid. A package with a
    /// path dependency or a dependency on a branch or a commit is skipped
    /// with a warning too. Each tag is warned about once.
    ///
    /// If both tags exist on one commit, the package is found through the
    /// tag `<name>-v<version>`. If they are on different commits and both
    /// are valid, it is [`ResolutionError::TwoTags`].
    ///
    /// The result is kept, so trying the version again reads nothing.
    pub fn try_version(
        &self,
        url: &GitUrl,
        name: &PackageName,
        version: &Version,
    ) -> Result<Option<Rc<GitPackage>>, ResolutionError> {
        let key = (normalized_url(url), name.clone(), version.clone());
        if let Some(result) = self.tried.borrow().get(&key) {
            return Ok(result.clone());
        }
        let tags = self
            .versions(url, name)?
            .remove(version)
            .unwrap_or_default();
        let candidates = match (tags.named, tags.root) {
            (Some(named), Some(root)) if named.commit == root.commit => {
                vec![(named, TagForm::Named)]
            }
            (named, root) => named
                .map(|tag| (tag, TagForm::Named))
                .into_iter()
                .chain(root.map(|tag| (tag, TagForm::Root)))
                .collect(),
        };
        let mut found = Vec::new();
        for (tag, form) in candidates {
            if let Some(package) = self.lookup(url, name, &tag, form)? {
                found.push((tag, form, package));
            }
        }
        let result = match found.len() {
            0 => None,
            1 => Some(Rc::new(found.remove(0).2)),
            _ => {
                // The candidates are in the order `Named`, `Root`.
                let (root, _, _) = found.remove(1);
                let (named, _, _) = found.remove(0);
                return Err(two_tags(url, name, version, root, named));
            }
        };
        self.tried.borrow_mut().insert(key, result.clone());
        Ok(result)
    }

    /// Whether the version `version` of the package `name` in the
    /// repository at `url` was tried and skipped.
    pub fn is_skipped(&self, url: &GitUrl, name: &PackageName, version: &Version) -> bool {
        let key = (normalized_url(url), name.clone(), version.clone());
        matches!(self.tried.borrow().get(&key), Some(None))
    }

    /// The tags of the repository at `url`, listed once.
    fn tags(&self, url: &GitUrl) -> Result<Rc<[Tag]>, ResolutionError> {
        let key = normalized_url(url);
        if let Some(tags) = self.tags.borrow().get(&key) {
            return Ok(tags.clone());
        }
        let tags: Rc<[Tag]> = self.git.list_tags(url)?.into();
        self.tags.borrow_mut().insert(key, tags.clone());
        Ok(tags)
    }

    /// Finds the package `name` at the tag `tag` of the form `form`, or
    /// returns `None` if the tag is not a valid version of it, with a
    /// warning where the design asks for one.
    fn lookup(
        &self,
        url: &GitUrl,
        name: &PackageName,
        tag: &Tag,
        form: TagForm,
    ) -> Result<Option<GitPackage>, ResolutionError> {
        let revision = Revision::Tag {
            tag: tag.name.clone(),
            commit: tag.commit.clone(),
        };
        let in_root = |dir: &PackagePath| form == TagForm::Named || dir.is_package_dir();
        let reason = match self
            .cache
            .git_package(self.git, url, &revision, name, self.output)
        {
            Ok(Lookup::Found(package)) if in_root(&package.dir) => return Ok(Some(*package)),
            Ok(Lookup::Found(_)) => return Ok(None),
            Ok(Lookup::NotInVersion(reason)) => match (form, &reason) {
                (TagForm::Named, _)
                | (TagForm::Root, NotInVersion::NoRootFile | NotInVersion::RootNotValid(_)) => {
                    reason.to_string()
                }
                (TagForm::Root, _) => return Ok(None),
            },
            Err(CacheError::UnversionedDependency {
                dir, dependency, ..
            }) => {
                if !in_root(&dir) {
                    return Ok(None);
                }
                unversioned_reason(&dependency)
            }
            Err(error) => return Err(error.into()),
        };
        let key = (normalized_url(url), tag.name.clone());
        if self.warned.borrow_mut().insert(key) {
            self.output
                .warning(format!("skipping {} of {url}: {reason}", tag.name), &[]);
        }
        Ok(None)
    }
}

/// The reason for skipping a release with the dependency `dependency`, such
/// as `its KnapSaC.toml has a path dependency on utils`.
fn unversioned_reason(dependency: &Unversioned) -> String {
    let what = match dependency {
        Unversioned::Path(name) => format!("a path dependency on {name}"),
        Unversioned::Branch(name, _) => format!("a dependency on a branch of {name}"),
        Unversioned::Rev(name, _) => format!("a dependency on a commit of {name}"),
    };
    format!("its {FILE_NAME} has {what}")
}

/// The error for the tags `root` and `named` of one version on different
/// commits.
fn two_tags(
    url: &GitUrl,
    name: &PackageName,
    version: &Version,
    root: Tag,
    named: Tag,
) -> ResolutionError {
    let width = named.name.as_str().len().max(root.name.as_str().len());
    let line = |tag: &Tag| format!("{:width$}  at {}", tag.name.as_str(), tag.commit);
    let details = vec![
        line(&root),
        line(&named),
        format!("Ask the maintainer of {name} to remove one of them."),
    ];
    ResolutionError::TwoTags {
        url: url.to_string(),
        name: name.clone(),
        version: Box::new(version.clone()),
        root: Box::new(root),
        named: Box::new(named),
        details,
    }
}
