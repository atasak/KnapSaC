//! Choosing one version of each package that the project needs (see
//! "Choosing versions" and "Where a package comes from" in
//! `doc/design/versions-and-lock-file.md`), with `pubgrub`, as "The crate"
//! in `doc/dev/conventions.md` describes.
//!
//! [`choose_versions`] gives the result as a [`LockFile`]. A package in
//! `pubgrub` is a [`PackageId`], its name and its source. A package without
//! versions, such as the project, has the one version `0.0.0`. A version
//! requirement becomes the set of the package's known versions that it
//! accepts, and `choose_version` tries them through [`Releases`], the locked
//! version first, then from the highest down.
//!
//! A conflict is reported as in "Conflicts" in the design: KnapSaC walks
//! `pubgrub`'s `DerivationTree` itself, with the text of each requirement
//! as it is written, and the versions of a depending package from the known
//! versions that were not skipped.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use pubgrub::{
    Dependencies, DependencyConstraints, DependencyProvider, DerivationTree, External,
    PackageResolutionStatistics, PubGrubError, Ranges,
};
use semver::{Version, VersionReq};

use super::tags::Releases;
use super::{ResolutionError, not_in_index};
use crate::cache::keys::normalized_url;
use crate::cache::package::{GitPackage, Lookup};
use crate::cache::{Cache, Revision, check_tag};
use crate::git::Git;
use crate::index::{Index, PackageIndex};
use crate::manifest::configuration::{Dependency, GitReference, Package};
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::{Commit, PackageName, RefName};
use crate::manifest::lock_file::{self, LockFile, LockedPackage, PackageKind, Repository};
use crate::output::Output;
use crate::project::dependency::{normalize, path_package};

/// A package while versions are chosen: its name and its source.
///
/// Two declarations of one name with different sources are two packages,
/// which [`choose_versions`] reports as two sources once it has chosen.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PackageId {
    /// The package's name.
    pub name: PackageName,
    /// Where it comes from.
    pub source: PackageSource,
}

/// Where a package comes from.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PackageSource {
    /// The project itself.
    Project,
    /// A path dependency: its directory, absolute, without `.` and `..`.
    Path(PathBuf),
    /// A Git repository, by its normalized URL (see "Keys" in
    /// `doc/design/central-cache.md`).
    Git {
        /// The normalized URL.
        key: String,
        /// Which versions or which commit.
        reference: GitSource,
    },
}

/// What a Git package uses of its repository.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GitSource {
    /// Its versions, from the tags.
    Versions,
    /// The newest commit of a branch, or the locked one.
    Branch(RefName),
    /// One commit.
    Rev(Commit),
}

/// The name only. KnapSaC writes its messages itself.
impl fmt::Display for PackageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name)
    }
}

impl PackageId {
    /// Whether the package has versions, rather than the one version
    /// `0.0.0`.
    fn has_versions(&self) -> bool {
        matches!(
            self.source,
            PackageSource::Git {
                reference: GitSource::Versions,
                ..
            }
        )
    }
}

/// A set of versions in `pubgrub`.
pub type VersionSet = Ranges<Version>;

/// What [`choose_versions`] keeps of a lock file.
#[derive(Debug, Clone, Copy)]
pub enum Keep<'a> {
    /// Nothing: every version is chosen again, as without a lock file or
    /// with `knapsac update`.
    Nothing,
    /// Every locked package while it fits: its version is tried first, and
    /// a branch keeps its locked commit, as when the lock file no longer
    /// fits.
    Fitting(&'a LockFile),
    /// `knapsac update <name>...`: the packages with these names are chosen
    /// again, and every other locked package is offered only its locked
    /// version, or keeps its locked commit.
    AllBut(&'a LockFile, &'a BTreeSet<PackageName>),
}

impl<'a> Keep<'a> {
    /// The lock file whose packages are kept, if any.
    fn lock_file(self) -> Option<&'a LockFile> {
        match self {
            Keep::Nothing => None,
            Keep::Fitting(lock) | Keep::AllBut(lock, _) => Some(lock),
        }
    }

    /// Whether the locked package `name` is kept, if it is in the lock
    /// file.
    fn keeps(self, name: &PackageName) -> bool {
        match self {
            Keep::Nothing => false,
            Keep::Fitting(_) => true,
            Keep::AllBut(_, again) => !again.contains(name),
        }
    }
}

/// The one version of a package without versions, which is never printed.
fn no_version() -> Version {
    Version::new(0, 0, 0)
}

/// Where [`choose_versions`] finds the versions of Git packages and their
/// `KnapSaC.toml`. Tests can replace the repositories with packages in
/// memory.
pub(crate) trait Repositories {
    /// The known versions of the package `name` in the repository at `url`.
    fn versions(&self, url: &GitUrl, name: &PackageName) -> Result<Vec<Version>, ResolutionError>;
    /// Tries a version, as [`Releases::try_version`] does: the package, or
    /// `None` if the version is skipped.
    fn try_version(
        &self,
        url: &GitUrl,
        name: &PackageName,
        version: &Version,
    ) -> Result<Option<Rc<GitPackage>>, ResolutionError>;
    /// Whether a version was tried and skipped, as
    /// [`Releases::is_skipped`] tells.
    fn is_skipped(&self, url: &GitUrl, name: &PackageName, version: &Version) -> bool;
    /// Checks that the locked tag `tag` of the version `version` of the
    /// package `name` still points to the locked `commit`:
    /// [`CacheError::MovedTag`](crate::cache::CacheError::MovedTag) if it
    /// points to another commit, and
    /// [`CacheError::MissingTag`](crate::cache::CacheError::MissingTag) if it
    /// is gone. Both suggest `knapsac update <name>`.
    fn check_locked_tag(
        &self,
        url: &GitUrl,
        name: &PackageName,
        version: &Version,
        tag: &RefName,
        commit: &Commit,
    ) -> Result<(), ResolutionError>;
    /// The newest commit of the branch `branch`.
    fn branch_commit(&self, url: &GitUrl, branch: &RefName) -> Result<Commit, ResolutionError>;
    /// The package `name` at the commit `commit`, for a dependency on a
    /// branch or a commit, which cannot be skipped.
    fn at_commit(
        &self,
        url: &GitUrl,
        name: &PackageName,
        commit: &Commit,
    ) -> Result<GitPackage, ResolutionError>;
    /// The package index, read the first time that it is needed.
    fn index(&self) -> Result<&Index, ResolutionError>;
    /// The location of the package index, for messages.
    fn index_location(&self) -> String;
}

/// The real repositories, through `git` and the central cache, and the
/// package index.
struct GitRepositories<'a> {
    releases: Releases<'a>,
    git: &'a Git<'a>,
    cache: &'a Cache,
    index: &'a PackageIndex,
    output: &'a Output,
}

impl Repositories for GitRepositories<'_> {
    fn versions(&self, url: &GitUrl, name: &PackageName) -> Result<Vec<Version>, ResolutionError> {
        Ok(self.releases.versions(url, name)?.into_keys().collect())
    }

    fn try_version(
        &self,
        url: &GitUrl,
        name: &PackageName,
        version: &Version,
    ) -> Result<Option<Rc<GitPackage>>, ResolutionError> {
        self.releases.try_version(url, name, version)
    }

    fn is_skipped(&self, url: &GitUrl, name: &PackageName, version: &Version) -> bool {
        self.releases.is_skipped(url, name, version)
    }

    fn check_locked_tag(
        &self,
        url: &GitUrl,
        name: &PackageName,
        version: &Version,
        tag: &RefName,
        commit: &Commit,
    ) -> Result<(), ResolutionError> {
        let tags = self
            .releases
            .versions(url, name)?
            .remove(version)
            .unwrap_or_default();
        let found = [tags.named, tags.root]
            .into_iter()
            .flatten()
            .find(|found| found.name == *tag)
            .map(|found| found.commit);
        Ok(check_tag(url, tag, commit, name, found)?)
    }

    fn branch_commit(&self, url: &GitUrl, branch: &RefName) -> Result<Commit, ResolutionError> {
        Ok(self.git.branch_commit(url, branch)?)
    }

    fn at_commit(
        &self,
        url: &GitUrl,
        name: &PackageName,
        commit: &Commit,
    ) -> Result<GitPackage, ResolutionError> {
        let revision = Revision::Commit(commit.clone());
        match self
            .cache
            .git_package(self.git, url, &revision, name, self.output)?
        {
            Lookup::Found(package) => Ok(*package),
            Lookup::NotInVersion(reason) => Err(ResolutionError::NotInCommit {
                name: name.clone(),
                url: url.to_string(),
                commit: commit.clone(),
                reason: Box::new(reason),
            }),
        }
    }

    fn index(&self) -> Result<&Index, ResolutionError> {
        self.index
            .get(self.cache, self.output)
            .map_err(|error| ResolutionError::Index(Box::new(error)))
    }

    fn index_location(&self) -> String {
        self.index.location_text()
    }
}

/// Chooses a version of each package that the project in `project_dir`,
/// whose `[package]` is `project`, needs, and returns the choice as the
/// contents of a lock file.
///
/// The versions of a Git package are its tags (see [`Releases`]). The
/// highest version that fits all requirements is chosen, with
/// backtracking. `keep` says which locked packages are kept: a kept
/// version is preferred while it fits, or with [`Keep::AllBut`] is the only
/// one offered, and a kept branch keeps its locked commit. Before a kept
/// version is tried, the tags are listed, and a locked tag that moved or is
/// gone is [`CacheError::MovedTag`](crate::cache::CacheError::MovedTag) or
/// [`CacheError::MissingTag`](crate::cache::CacheError::MissingTag), also
/// when its commit is in the cache. The project decides the
/// source of every name that it declares (see "Where a package comes from"
/// in `doc/design/versions-and-lock-file.md`). After a successful choice, it
/// warns about each requirement that is not checked, of a package in the
/// result.
///
/// No choice is [`ResolutionError::Conflict`], with the report of the
/// design, or [`ResolutionError::NoKnownVersion`] if a requirement has no
/// known version that was not skipped. With [`Keep::AllBut`], a conflict
/// leaves out the requirements on kept packages, except those that exclude
/// the kept version, and ends with the command that also chooses the kept
/// packages in it again. Two sources for one name
/// in the result [`ResolutionError::TwoSources`].
///
/// A dependency from the package index reads the index from `index`, the
/// first time that one is converted, and is the Git package at the URL that
/// the index gives, so a Git dependency on that URL is the same package. A
/// name that the index does not list is [`ResolutionError::NotInIndex`]. A
/// locked package from the index is kept also when the index gives another
/// URL: its locked tag is then checked there, and the lock file gets the new
/// URL. A package is locked with `source = "index"` if a package in the
/// result declares it from the index, where the project decides as above.
///
/// ```
/// use knapsac::cache::Cache;
/// use knapsac::git::Git;
/// use knapsac::manifest::configuration::Configuration;
/// use knapsac::manifest::identifiers::PackageName;
/// use knapsac::manifest::lock_file::{PackageKind, Reference};
/// use knapsac::resolution::choice::{Keep, choose_versions};
/// use knapsac::testing::{TestDir, no_index, no_output};
///
/// let dir = TestDir::new();
/// let library = "[library]\ndirs = \"src\"\n";
/// let fft = format!("[package]\nname = \"fft\"\n\n{library}");
/// let remote = dir.bare_remote("fft", &[("KnapSaC.toml", &fft)]);
/// dir.tag(&remote, "v1.0.0", false);
/// let toml = format!(
///     "[package]\nname = \"matrix\"\n\n{library}\n[dependencies]\nfft = {{ git = \"{}\", version = \"1\" }}\n",
///     remote.display()
/// );
/// let project = Configuration::parse(&toml, &dir.path().join("KnapSaC.toml")).unwrap();
/// let output = no_output();
/// let git = Git::new(&output);
/// let cache = Cache::open(&dir.path().join("cache"), &output).unwrap();
/// let project = project.package.unwrap();
/// let index = no_index();
/// let lock = choose_versions(dir.path(), &project, Keep::Nothing, &git, &cache, &index, &output).unwrap();
/// let fft = &lock.packages[&PackageName::new("fft").unwrap()];
/// let PackageKind::Repository(repository) = &fft.kind else { panic!("fft is from Git") };
/// let Reference::Version { version, .. } = &repository.reference else { panic!("a version") };
/// assert_eq!(version.to_string(), "1.0.0");
/// ```
pub fn choose_versions(
    project_dir: &Path,
    project: &Package,
    keep: Keep,
    git: &Git,
    cache: &Cache,
    index: &PackageIndex,
    output: &Output,
) -> Result<LockFile, ResolutionError> {
    let repositories = GitRepositories {
        releases: Releases::new(git, cache, output),
        git,
        cache,
        index,
        output,
    };
    choose_with(&repositories, project_dir, project, keep, output)
}

/// [`choose_versions`] with the Git packages from `repositories`.
pub(crate) fn choose_with<R: Repositories>(
    repositories: &R,
    project_dir: &Path,
    project: &Package,
    keep: Keep,
    output: &Output,
) -> Result<LockFile, ResolutionError> {
    let provider = Provider {
        repositories,
        project_dir: normalize(project_dir),
        project,
        keep,
        urls: RefCell::default(),
        versions: RefCell::default(),
        found: RefCell::default(),
        paths: RefCell::default(),
        dependencies: RefCell::default(),
        requirements: RefCell::default(),
        unchecked: RefCell::default(),
        index_keys: RefCell::default(),
        from_index: RefCell::default(),
    };
    let root = PackageId {
        name: project.name.clone(),
        source: PackageSource::Project,
    };
    let selected: BTreeMap<PackageId, Version> =
        match pubgrub::resolve(&provider, root.clone(), no_version()) {
            Ok(selected) => selected.into_iter().collect(),
            Err(PubGrubError::NoSolution(tree)) => return Err(provider.conflict(&root, tree)),
            Err(PubGrubError::ErrorChoosingVersion { source, .. })
            | Err(PubGrubError::ErrorRetrievingDependencies { source, .. })
            | Err(PubGrubError::ErrorInShouldCancel(source)) => return Err(source),
        };
    provider.check_sources(&root, &selected)?;
    provider.warn_unchecked(&selected, output);
    Ok(provider.lock_file(&selected))
}

/// The `DependencyProvider` of `pubgrub`, which keeps what it finds for one
/// choice.
struct Provider<'a, R: Repositories> {
    repositories: &'a R,
    /// The project's directory, without `.` and `..`.
    project_dir: PathBuf,
    project: &'a Package,
    keep: Keep<'a>,
    /// The URL of each repository, by normalized URL, as first declared.
    urls: RefCell<HashMap<String, GitUrl>>,
    /// The known versions of each package with versions, from low to high.
    versions: RefCell<HashMap<PackageId, Rc<[Version]>>>,
    /// The package of each Git version that was chosen or read.
    found: RefCell<HashMap<(PackageId, Version), Rc<GitPackage>>>,
    /// The path dependencies, by directory: their packages, and whether
    /// they were declared with `absolute-path` where they were first
    /// declared.
    paths: RefCell<BTreeMap<PathBuf, (Rc<Package>, bool)>>,
    /// The dependencies of each version whose dependencies were read.
    dependencies: RefCell<HashMap<(PackageId, Version), Vec<PackageId>>>,
    /// The text of each version requirement on a package with versions, by
    /// the package and version that has it and the package it is on, such
    /// as `^0.3`, for the conflict reports.
    requirements: RefCell<HashMap<(PackageId, Version, PackageId), String>>,
    /// The requirements that are not checked: the package and version that
    /// has the requirement, and the warning.
    unchecked: RefCell<Vec<(PackageId, Version, String)>>,
    /// The normalized URL that the index gives for each name that a
    /// dependency from the index asked for.
    index_keys: RefCell<HashMap<PackageName, String>>,
    /// The dependencies from the index: the package and version that
    /// declares it, and the package that it is on.
    from_index: RefCell<HashSet<(PackageId, Version, PackageId)>>,
}

impl<R: Repositories> DependencyProvider for Provider<'_, R> {
    type P = PackageId;
    type V = Version;
    type VS = VersionSet;
    type Priority = Reverse<usize>;
    type M = String;
    type Err = ResolutionError;

    /// Packages with fewer versions to choose from first.
    fn prioritize(
        &self,
        package: &PackageId,
        range: &VersionSet,
        _: &PackageResolutionStatistics,
    ) -> Self::Priority {
        if !package.has_versions() {
            return Reverse(1);
        }
        let versions = self.versions.borrow();
        let count = versions.get(package).map_or(0, |versions| {
            versions.iter().filter(|v| range.contains(v)).count()
        });
        Reverse(count)
    }

    /// The kept locked version first, if it is in `range`, then the others
    /// from the highest down, skipping the versions that are not valid. The
    /// locked tag of the kept version must still point to its locked
    /// commit.
    fn choose_version(
        &self,
        package: &PackageId,
        range: &VersionSet,
    ) -> Result<Option<Version>, ResolutionError> {
        if !package.has_versions() {
            return Ok(range.contains(&no_version()).then(no_version));
        }
        let versions = self.known_versions(package)?;
        let locked = self.locked_version(package).filter(|v| range.contains(v));
        let others = versions
            .iter()
            .rev()
            .filter(|v| range.contains(v) && Some(*v) != locked.as_ref());
        let url = self.url(package);
        if let Some(version) = &locked
            && let Some(repository) = self.kept_repository(package)
            && let lock_file::Reference::Version { tag, .. } = &repository.reference
        {
            self.repositories.check_locked_tag(
                &url,
                &package.name,
                version,
                tag,
                &repository.commit,
            )?;
        }
        for version in locked.iter().chain(others) {
            if let Some(found) = self
                .repositories
                .try_version(&url, &package.name, version)?
            {
                self.found
                    .borrow_mut()
                    .insert((package.clone(), version.clone()), found);
                return Ok(Some(version.clone()));
            }
        }
        Ok(None)
    }

    fn get_dependencies(
        &self,
        package: &PackageId,
        version: &Version,
    ) -> Result<Dependencies<PackageId, VersionSet, String>, ResolutionError> {
        let (declared, declared_in) = self.declared(package, version)?;
        let mut constraints = Vec::new();
        for (name, dependency) in &declared {
            let constraint =
                self.convert(package, version, declared_in.as_deref(), name, dependency)?;
            constraints.push(constraint);
        }
        self.dependencies.borrow_mut().insert(
            (package.clone(), version.clone()),
            constraints
                .iter()
                .map(|(target, _)| target.clone())
                .collect(),
        );
        Ok(Dependencies::Available(DependencyConstraints::from_iter(
            constraints,
        )))
    }
}

impl<R: Repositories> Provider<'_, R> {
    /// The dependencies that the version `version` of `package` declares,
    /// with the directory that relative paths in them start from.
    #[allow(clippy::type_complexity)]
    fn declared(
        &self,
        package: &PackageId,
        version: &Version,
    ) -> Result<(BTreeMap<PackageName, Dependency>, Option<PathBuf>), ResolutionError> {
        match &package.source {
            PackageSource::Project => Ok((
                self.project.dependencies.clone(),
                Some(self.project_dir.clone()),
            )),
            PackageSource::Path(dir) => {
                let (read, _) = self.paths.borrow()[dir].clone();
                Ok((read.dependencies.clone(), Some(dir.clone())))
            }
            PackageSource::Git { reference, .. } => {
                let found = match reference {
                    GitSource::Versions => self
                        .found
                        .borrow()
                        .get(&(package.clone(), version.clone()))
                        .cloned()
                        .expect("pubgrub reads the dependencies of a chosen version"),
                    GitSource::Branch(_) | GitSource::Rev(_) => self.at_commit(package)?,
                };
                Ok((found.package.dependencies.clone(), None))
            }
        }
    }

    /// The package of a dependency on a branch or a commit, at the locked
    /// commit of the branch, or its newest one.
    fn at_commit(&self, package: &PackageId) -> Result<Rc<GitPackage>, ResolutionError> {
        let url = self.url(package);
        let commit = match &package.source {
            PackageSource::Git {
                reference: GitSource::Branch(branch),
                key,
            } => match self.locked_branch(&package.name, key, branch) {
                Some(commit) => commit,
                None => self.repositories.branch_commit(&url, branch)?,
            },
            PackageSource::Git {
                reference: GitSource::Rev(commit),
                ..
            } => commit.clone(),
            _ => unreachable!("only a branch or a commit is read at a commit"),
        };
        let found = Rc::new(self.repositories.at_commit(&url, &package.name, &commit)?);
        self.found
            .borrow_mut()
            .insert((package.clone(), no_version()), found.clone());
        Ok(found)
    }

    /// The package and the set of versions for the dependency `dependency`
    /// on `name`, of the version `version` of `depender`, whose relative
    /// paths start from `declared_in`.
    ///
    /// A dependency on the project's name is the project, and the project's
    /// own declaration of `name` replaces that of every other package. A
    /// requirement on a package without versions is recorded as not
    /// checked.
    fn convert(
        &self,
        depender: &PackageId,
        version: &Version,
        declared_in: Option<&Path>,
        name: &PackageName,
        dependency: &Dependency,
    ) -> Result<(PackageId, VersionSet), ResolutionError> {
        let requirement = requirement_of(dependency);
        let is_project = depender.source == PackageSource::Project;
        let target = if *name == self.project.name {
            PackageId {
                name: name.clone(),
                source: PackageSource::Project,
            }
        } else {
            let (declared, declared_in) = match self.project.dependencies.get(name) {
                Some(declared) if !is_project => (declared, Some(self.project_dir.as_path())),
                _ => (dependency, declared_in),
            };
            let target = self.source_of(depender, version, declared_in, name, declared)?;
            if matches!(declared, Dependency::Index { .. }) {
                self.from_index.borrow_mut().insert((
                    depender.clone(),
                    version.clone(),
                    target.clone(),
                ));
            }
            target
        };
        if !target.has_versions() {
            if let Some(requirement) = &requirement {
                let reason = match target.source {
                    PackageSource::Project => format!("{name} is the project"),
                    _ => format!(
                        "{} uses {name} {}",
                        self.project.name,
                        self.describe_source(&target)
                    ),
                };
                let warning = format!(
                    "{} requires {name} {requirement}, which is not checked: {reason}",
                    self.describe(depender, version)
                );
                self.unchecked
                    .borrow_mut()
                    .push((depender.clone(), version.clone(), warning));
            }
            return Ok((target, Ranges::full()));
        }
        let versions = self.known_versions(&target)?;
        if let Some(requirement) = &requirement {
            self.requirements.borrow_mut().insert(
                (depender.clone(), version.clone(), target.clone()),
                requirement.to_string(),
            );
        }
        let mut set = match requirement {
            Some(requirement) => versions
                .iter()
                .filter(|v| requirement.matches(v))
                .fold(Ranges::empty(), |set, v| {
                    set.union(&Ranges::singleton(v.clone()))
                }),
            None => Ranges::full(),
        };
        if let Some(pinned) = self.pinned(&target) {
            set = set.intersection(&Ranges::singleton(pinned));
        }
        Ok((target, set))
    }

    /// The package that the declaration `dependency` of `name` gives, whose
    /// relative paths start from `declared_in`.
    fn source_of(
        &self,
        depender: &PackageId,
        version: &Version,
        declared_in: Option<&Path>,
        name: &PackageName,
        dependency: &Dependency,
    ) -> Result<PackageId, ResolutionError> {
        let source = match dependency {
            Dependency::Index {
                version: requirement,
            } => {
                let found = self
                    .repositories
                    .index()?
                    .git(name)
                    .map_err(|error| ResolutionError::Index(Box::new(error)))?;
                let Some(url) = found else {
                    return Err(not_in_index(
                        name,
                        self.repositories.index_location(),
                        &self.describe(depender, version),
                        requirement,
                    ));
                };
                let key = normalized_url(url);
                // The lock file gets the URL as the index gives it.
                self.urls.borrow_mut().insert(key.clone(), url.clone());
                self.index_keys
                    .borrow_mut()
                    .insert(name.clone(), key.clone());
                PackageSource::Git {
                    key,
                    reference: GitSource::Versions,
                }
            }
            Dependency::Git { url, reference } => {
                let key = normalized_url(url);
                self.urls
                    .borrow_mut()
                    .entry(key.clone())
                    .or_insert_with(|| url.clone());
                let reference = match reference {
                    GitReference::Version(_) => GitSource::Versions,
                    GitReference::Branch(branch) => GitSource::Branch(branch.clone()),
                    GitReference::Rev(commit) => GitSource::Rev(commit.clone()),
                };
                PackageSource::Git { key, reference }
            }
            Dependency::RelativePath(path) | Dependency::AbsolutePath(path) => {
                let absolute = matches!(dependency, Dependency::AbsolutePath(_));
                let declared_in =
                    declared_in.expect("only the project and path dependencies have paths");
                let dir = normalize(&declared_in.join(path));
                if !self.paths.borrow().contains_key(&dir) {
                    // Read here, so that an error names the `KnapSaC.toml`
                    // that declares it.
                    let read = path_package(declared_in, name, path)
                        .map_err(|error| ResolutionError::Dependency(Box::new(error)))?;
                    self.paths
                        .borrow_mut()
                        .insert(dir.clone(), (Rc::new(read.package), absolute));
                }
                PackageSource::Path(dir)
            }
        };
        Ok(PackageId {
            name: name.clone(),
            source,
        })
    }

    /// The known versions of `package`, listed once. A kept locked version
    /// is known even if its tag is gone, so that trying it gives the error
    /// of a missing tag.
    fn known_versions(&self, package: &PackageId) -> Result<Rc<[Version]>, ResolutionError> {
        if let Some(versions) = self.versions.borrow().get(package) {
            return Ok(versions.clone());
        }
        let mut versions = self
            .repositories
            .versions(&self.url(package), &package.name)?;
        if let Some(locked) = self.locked_version(package)
            && let Err(index) = versions.binary_search(&locked)
        {
            versions.insert(index, locked);
        }
        let versions: Rc<[Version]> = versions.into();
        self.versions
            .borrow_mut()
            .insert(package.clone(), versions.clone());
        Ok(versions)
    }

    /// The URL of a Git package, as first declared.
    fn url(&self, package: &PackageId) -> GitUrl {
        let PackageSource::Git { key, .. } = &package.source else {
            unreachable!("only a Git package has a URL")
        };
        self.urls.borrow()[key].clone()
    }

    /// The kept locked package called `name` from the repository with the
    /// normalized URL `key`, if any. A locked package from the index is also
    /// the one at the URL that the index now gives, when its repository
    /// moved.
    fn locked_repository(&self, name: &PackageName, key: &str) -> Option<&Repository> {
        if !self.keep.keeps(name) {
            return None;
        }
        let locked = self.keep.lock_file()?.packages.get(name)?;
        let moved = |repository: &Repository| {
            repository.source == lock_file::Source::Index
                && self.index_keys.borrow().get(name).map(String::as_str) == Some(key)
        };
        match &locked.kind {
            PackageKind::Repository(repository)
                if normalized_url(&repository.git) == key || moved(repository) =>
            {
                Some(repository)
            }
            _ => None,
        }
    }

    /// The kept locked package of a Git package, if any.
    fn kept_repository(&self, package: &PackageId) -> Option<&Repository> {
        let PackageSource::Git { key, .. } = &package.source else {
            return None;
        };
        self.locked_repository(&package.name, key)
    }

    /// The kept locked version of a package with versions, if any.
    fn locked_version(&self, package: &PackageId) -> Option<Version> {
        if !package.has_versions() {
            return None;
        }
        match &self.kept_repository(package)?.reference {
            lock_file::Reference::Version { version, .. } => Some(version.clone()),
            _ => None,
        }
    }

    /// The only version that `package` is offered with [`Keep::AllBut`]:
    /// its kept locked version, if any.
    fn pinned(&self, package: &PackageId) -> Option<Version> {
        match self.keep {
            Keep::AllBut(..) => self.locked_version(package),
            Keep::Nothing | Keep::Fitting(_) => None,
        }
    }

    /// The kept locked commit of the branch `branch` of the package `name`,
    /// if any.
    fn locked_branch(&self, name: &PackageName, key: &str, branch: &RefName) -> Option<Commit> {
        let repository = self.locked_repository(name, key)?;
        match &repository.reference {
            lock_file::Reference::Branch(locked) if locked == branch => {
                Some(repository.commit.clone())
            }
            _ => None,
        }
    }

    /// A package with its version, such as `solvers 1.0.0`, or only its
    /// name if it has no versions.
    fn describe(&self, package: &PackageId, version: &Version) -> String {
        if package.has_versions() {
            format!("{} {version}", package.name)
        } else {
            package.name.to_string()
        }
    }

    /// Where a package comes from, such as `from ../fft` or
    /// `from https://github.com/someone/plot.git, branch main`.
    fn describe_source(&self, package: &PackageId) -> String {
        self.describe_declared(package, false)
    }

    /// Where a package comes from, as [`Provider::describe_source`], or
    /// such as `from the index (https://gitlab.com/sac/fft.git)` if it is
    /// declared from the index.
    fn describe_declared(&self, package: &PackageId, from_index: bool) -> String {
        if from_index {
            return format!("from the index ({})", self.url(package));
        }
        match &package.source {
            PackageSource::Project => "from the project".to_string(),
            PackageSource::Path(_) => format!("from {}", self.path_text(package)),
            PackageSource::Git { reference, .. } => {
                let url = self.url(package);
                match reference {
                    GitSource::Versions => format!("from {url}"),
                    GitSource::Branch(branch) => format!("from {url}, branch {branch}"),
                    GitSource::Rev(commit) => format!("from {url}, commit {commit}"),
                }
            }
        }
    }

    /// The directory of a path dependency, relative to the project's
    /// directory, or absolute if it was declared with `absolute-path`.
    fn path_text(&self, package: &PackageId) -> String {
        let PackageSource::Path(dir) = &package.source else {
            unreachable!("only a path dependency has a directory")
        };
        if self.paths.borrow()[dir].1 {
            dir.to_string_lossy().into_owned()
        } else {
            relative_path(&self.project_dir, dir)
                .to_string_lossy()
                .into_owned()
        }
    }

    /// Fails if the result `selected` has two sources for one name, with a
    /// line for each source and the shortest chain of packages from the
    /// project `root` that declares it.
    fn check_sources(
        &self,
        root: &PackageId,
        selected: &BTreeMap<PackageId, Version>,
    ) -> Result<(), ResolutionError> {
        let mut by_name: BTreeMap<&PackageName, Vec<&PackageId>> = BTreeMap::new();
        for package in selected.keys() {
            by_name.entry(&package.name).or_default().push(package);
        }
        let Some((name, packages)) = by_name.into_iter().find(|(_, ids)| ids.len() > 1) else {
            return Ok(());
        };
        let chains = self.chains(root, selected);
        let mut details = Vec::new();
        for package in packages {
            // The shortest chain to a package that declares this source.
            let (depender, chain) = chains
                .iter()
                .filter(|(depender, _)| {
                    let key = ((*depender).clone(), selected[*depender].clone());
                    self.dependencies.borrow()[&key].contains(package)
                })
                .min_by_key(|(_, chain)| (chain.len(), chain.join(" → ")))
                .expect("a package in the result is a dependency of another");
            let from_index = self.from_index.borrow().contains(&(
                depender.clone(),
                selected[depender].clone(),
                package.clone(),
            ));
            details.push(format!(
                "{} depends on {name} {}",
                chain.join(" → "),
                self.describe_declared(package, from_index)
            ));
        }
        details.push(format!(
            "A build uses one package per name. Declare {name} in {}'s KnapSaC.toml to",
            self.project.name
        ));
        details.push("choose its source.".to_string());
        Err(ResolutionError::TwoSources {
            name: name.clone(),
            details,
        })
    }

    /// The shortest chain of names from the project `root` to each package
    /// in `selected`, such as `matrix → solvers`.
    fn chains(
        &self,
        root: &PackageId,
        selected: &BTreeMap<PackageId, Version>,
    ) -> BTreeMap<PackageId, Vec<String>> {
        let dependencies = self.dependencies.borrow();
        shortest_chains(root, |package| {
            let key = (package.clone(), selected[package].clone());
            dependencies[&key].clone()
        })
    }

    /// The shortest chain of names from the project `root` to each package
    /// whose dependencies or whose dependents' dependencies were read, over
    /// the dependencies of every version that was tried.
    fn tried_chains(&self, root: &PackageId) -> BTreeMap<PackageId, Vec<String>> {
        let mut edges: BTreeMap<&PackageId, BTreeSet<&PackageId>> = BTreeMap::new();
        let dependencies = self.dependencies.borrow();
        for ((package, _), targets) in dependencies.iter() {
            edges.entry(package).or_default().extend(targets);
        }
        shortest_chains(root, |package| {
            edges
                .get(package)
                .map(|targets| targets.iter().map(|&target| target.clone()).collect())
                .unwrap_or_default()
        })
    }

    /// The error for the conflict that `pubgrub` explains with `tree`, for
    /// the project `root`: [`ResolutionError::NoKnownVersion`] if a
    /// requirement has no known version that was not skipped, and
    /// [`ResolutionError::Conflict`] otherwise.
    ///
    /// The report has a line for each requirement in the tree, those of the
    /// project first, and among them the one on the package of the conflict,
    /// then by the length of the chain to the depending package. A set of
    /// versions of a depending package is printed from the known versions
    /// in it that were not skipped, and a requirement from the table that
    /// `convert` fills.
    fn conflict(&self, root: &PackageId, mut tree: Tree) -> ResolutionError {
        tree.collapse_no_versions();
        let chains = self.tried_chains(root);
        let depth = |package: &PackageId| chains.get(package).map_or(usize::MAX, Vec::len);
        let mut requirements = Vec::new();
        collect_requirements(&tree, &mut requirements);
        let mut requirements = merge_dependents(requirements);
        let conflicting = self.conflicting(&requirements, &tree);
        requirements.sort_by(|a, b| {
            let key = |r: &Requirement| {
                (
                    depth(&r.depender),
                    Some(&r.target) != conflicting.as_ref(),
                    r.depender.clone(),
                    r.target.clone(),
                )
            };
            key(a).cmp(&key(b))
        });
        let unknown = requirements.iter().find(|requirement| {
            requirement.target.has_versions()
                && self.pinned(&requirement.target).is_none()
                && self
                    .unskipped(&requirement.target, &requirement.target_set)
                    .is_empty()
        });
        if let Some(unknown) = unknown {
            return self.no_known_version(unknown, &requirements, &chains);
        }
        let name = conflicting
            .as_ref()
            .or(requirements.first().map(|requirement| &requirement.target))
            .map_or_else(|| root.name.clone(), |package| package.name.clone());
        let mut details: Vec<String> = Vec::new();
        // A kept package's only version is no requirement, so it is only
        // named in the conclusion, unless the requirement excludes it.
        for requirement in requirements
            .iter()
            .filter(|r| self.pinned(&r.target).is_none() || self.excludes_kept(r))
        {
            let (depender, plural) = self.depender_text(requirement);
            let verb = if plural { "depend" } else { "depends" };
            let line = format!("{depender} {verb} on {}", self.target_text(requirement));
            if !details.contains(&line) {
                details.push(line);
            }
        }
        let mut used: Vec<String> = Vec::new();
        let mut last = None;
        for requirement in requirements.iter().filter(|r| r.depender == *root) {
            let text = self.target_text(requirement);
            if Some(&requirement.target) == conflicting.as_ref() {
                last = Some(text);
            } else if !used.contains(&text) {
                used.push(text);
            }
        }
        if last.is_none() {
            last = used.pop();
        }
        if let Some(last) = last {
            let line = if used.is_empty() {
                format!("So {} cannot use {last}.", root.name)
            } else {
                format!(
                    "So {} cannot use {} together with {last}.",
                    root.name,
                    and_list(&used)
                )
            };
            details.push(line);
        }
        if let Keep::AllBut(_, again) = self.keep {
            let kept: BTreeSet<&PackageName> = requirements
                .iter()
                .flat_map(|r| [&r.depender, &r.target])
                .filter(|package| self.kept_repository(package).is_some())
                .map(|package| &package.name)
                .collect();
            if !kept.is_empty() {
                let names: BTreeSet<&PackageName> = again.iter().chain(kept).collect();
                let names: Vec<String> = names.iter().map(ToString::to_string).collect();
                details.push(format!(
                    "To change these too, run `knapsac update {}`.",
                    names.join(" ")
                ));
            }
        }
        ResolutionError::Conflict {
            name,
            details,
            tree: Box::new(tree),
        }
    }

    /// The package of the conflict: the first package with versions, by
    /// name, whose requirements in `requirements` leave together no known
    /// version that was not skipped. If there is none, the package that the
    /// deepest derivation in `tree` removes.
    fn conflicting(&self, requirements: &[Requirement], tree: &Tree) -> Option<PackageId> {
        let mut sets: BTreeMap<&PackageId, (usize, VersionSet)> = BTreeMap::new();
        for requirement in requirements {
            let (count, set) = sets
                .entry(&requirement.target)
                .or_insert((0, Ranges::full()));
            *count += 1;
            *set = set.intersection(&requirement.target_set);
        }
        sets.into_iter()
            .find(|(package, (count, set))| {
                *count > 1 && package.has_versions() && self.unskipped(package, set).is_empty()
            })
            .map(|(package, _)| package.clone())
            .or_else(|| eliminated(tree))
    }

    /// The error for `unknown`, a requirement on a set without versions
    /// that could be tried, with a line for each chain that has this
    /// requirement among `requirements`.
    fn no_known_version(
        &self,
        unknown: &Requirement,
        requirements: &[Requirement],
        chains: &BTreeMap<PackageId, Vec<String>>,
    ) -> ResolutionError {
        let target = &unknown.target;
        let requirement = self
            .requirement_text(unknown)
            .unwrap_or_else(|| self.versions_text(target, &unknown.target_set).0);
        let mut details = Vec::new();
        for same in requirements
            .iter()
            .filter(|r| r.target == *target && r.target_set == unknown.target_set)
        {
            let chain = chains
                .get(&same.depender)
                .map_or_else(|| same.depender.name.to_string(), |chain| chain.join(" → "));
            let line = format!("{chain} depends on {} {requirement}", target.name);
            if !details.contains(&line) {
                details.push(line);
            }
        }
        let known = self.unskipped(target, &Ranges::full());
        let url = self.url(target);
        details.push(match known.as_slice() {
            [] => format!("{url} has no versions"),
            [one] => format!("{url} has 1 version, {one}"),
            [first, .., last] => format!("{url} has {} versions, {first} to {last}", known.len()),
        });
        let versions = self.known_versions_in(target, &unknown.target_set);
        if !versions.is_empty() {
            let list: Vec<String> = versions.iter().map(Version::to_string).collect();
            let (fit, were) = if list.len() == 1 {
                ("fits", "was")
            } else {
                ("fit", "were")
            };
            details.push(format!(
                "{} {fit}, but {were} skipped (see the warnings above)",
                and_list(&list)
            ));
        }
        ResolutionError::NoKnownVersion {
            name: target.name.clone(),
            requirement,
            details,
        }
    }

    /// The known versions of `package` in `set`, from low to high.
    fn known_versions_in(&self, package: &PackageId, set: &VersionSet) -> Vec<Version> {
        self.versions
            .borrow()
            .get(package)
            .map(|versions| {
                versions
                    .iter()
                    .filter(|v| set.contains(v))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The known versions of `package` in `set` that were not found to be
    /// skipped, from low to high.
    fn unskipped(&self, package: &PackageId, set: &VersionSet) -> Vec<Version> {
        let url = self.url(package);
        self.known_versions_in(package, set)
            .into_iter()
            .filter(|v| !self.repositories.is_skipped(&url, &package.name, v))
            .collect()
    }

    /// The versions of `package` in `set` that were not skipped, such as
    /// `1.2.0 to 1.4.1`, and whether there are several. Consecutive known
    /// versions are printed as a range.
    fn versions_text(&self, package: &PackageId, set: &VersionSet) -> (String, bool) {
        let unskipped = self.unskipped(package, &Ranges::full());
        let mut runs: Vec<(&Version, &Version)> = Vec::new();
        let mut previous_in = false;
        let mut count = 0;
        for version in &unskipped {
            let inside = set.contains(version);
            if inside {
                count += 1;
                match runs.last_mut() {
                    Some((_, last)) if previous_in => *last = version,
                    _ => runs.push((version, version)),
                }
            }
            previous_in = inside;
        }
        let parts: Vec<String> = runs
            .iter()
            .map(|(first, last)| {
                if first == last {
                    first.to_string()
                } else {
                    format!("{first} to {last}")
                }
            })
            .collect();
        (and_list(&parts), count > 1)
    }

    /// The depending side of a requirement, such as `matrix` or
    /// `blas 1.2.0 to 1.4.1`, and whether it has several versions.
    fn depender_text(&self, requirement: &Requirement) -> (String, bool) {
        let depender = &requirement.depender;
        if !depender.has_versions() {
            return (depender.name.to_string(), false);
        }
        let (versions, plural) = self.versions_text(depender, &requirement.depender_set);
        (format!("{} {versions}", depender.name), plural)
    }

    /// The text of the requirement as it is written in the depending
    /// package, of its lowest version that has one.
    fn requirement_text(&self, requirement: &Requirement) -> Option<String> {
        let versions = if requirement.depender.has_versions() {
            self.known_versions_in(&requirement.depender, &requirement.depender_set)
        } else {
            vec![no_version()]
        };
        let table = self.requirements.borrow();
        versions.into_iter().find_map(|version| {
            table
                .get(&(
                    requirement.depender.clone(),
                    version,
                    requirement.target.clone(),
                ))
                .cloned()
        })
    }

    /// Whether `requirement` is on a kept package and excludes its only
    /// version.
    fn excludes_kept(&self, requirement: &Requirement) -> bool {
        self.pinned(&requirement.target)
            .is_some_and(|pinned| !requirement.target_set.contains(&pinned))
    }

    /// The package that a requirement is on, with the requirement, such as
    /// `fft ^0.3`, or only the name for every version. A requirement on a
    /// kept package gives its only version, unless it excludes that version.
    fn target_text(&self, requirement: &Requirement) -> String {
        let target = &requirement.target;
        if let Some(pinned) = self.pinned(target)
            && requirement.target_set.contains(&pinned)
        {
            return format!("{} {pinned}", target.name);
        }
        if requirement.target_set == Ranges::full() || !target.has_versions() {
            return target.name.to_string();
        }
        let text = self
            .requirement_text(requirement)
            .unwrap_or_else(|| self.versions_text(target, &requirement.target_set).0);
        format!("{} {text}", target.name)
    }

    /// Prints the warning of each requirement that is not checked, of a
    /// version in the result, once.
    fn warn_unchecked(&self, selected: &BTreeMap<PackageId, Version>, output: &Output) {
        let mut printed = BTreeSet::new();
        for (package, version, warning) in self.unchecked.borrow().iter() {
            if selected.get(package) == Some(version) && printed.insert(warning) {
                output.warning(warning, &[]);
            }
        }
    }

    /// The lock file of the result `selected`.
    fn lock_file(&self, selected: &BTreeMap<PackageId, Version>) -> LockFile {
        let dependencies = self.dependencies.borrow();
        let found = self.found.borrow();
        let from_index = self.from_index.borrow();
        let is_from_index = |package: &PackageId| {
            from_index.iter().any(|(depender, version, target)| {
                target == package && selected.get(depender) == Some(version)
            })
        };
        let mut lock = LockFile::default();
        for (package, version) in selected {
            let key = (package.clone(), version.clone());
            let kind = match &package.source {
                PackageSource::Project => PackageKind::Project,
                PackageSource::Path(dir) => {
                    if self.paths.borrow()[dir].1 {
                        PackageKind::AbsolutePath(self.path_text(package))
                    } else {
                        PackageKind::RelativePath(self.path_text(package))
                    }
                }
                PackageSource::Git { reference, .. } => {
                    let found = &found[&key];
                    let reference = match (reference, &found.revision) {
                        (GitSource::Versions, Revision::Tag { tag, .. }) => {
                            lock_file::Reference::Version {
                                version: version.clone(),
                                tag: tag.clone(),
                            }
                        }
                        (GitSource::Branch(branch), _) => {
                            lock_file::Reference::Branch(branch.clone())
                        }
                        _ => lock_file::Reference::Rev,
                    };
                    let source = if is_from_index(package) {
                        lock_file::Source::Index
                    } else {
                        lock_file::Source::Git
                    };
                    PackageKind::Repository(Repository {
                        source,
                        git: self.url(package),
                        dir: found.dir.clone(),
                        reference,
                        commit: found.revision.commit().clone(),
                    })
                }
            };
            let names = dependencies[&key]
                .iter()
                .map(|target| target.name.clone())
                .collect();
            lock.packages.insert(
                package.name.clone(),
                LockedPackage {
                    kind,
                    dependencies: names,
                },
            );
        }
        lock
    }
}

/// The explanation of a conflict from `pubgrub`.
type Tree = DerivationTree<PackageId, VersionSet, String>;

/// A requirement in a conflict: the versions `depender_set` of `depender`
/// depend on `target` in `target_set`.
#[derive(Debug, Clone, PartialEq)]
struct Requirement {
    depender: PackageId,
    depender_set: VersionSet,
    target: PackageId,
    target_set: VersionSet,
}

/// Adds the requirements in `tree` to `found`, each once.
fn collect_requirements(tree: &Tree, found: &mut Vec<Requirement>) {
    match tree {
        DerivationTree::External(External::FromDependencyOf(
            depender,
            depender_set,
            target,
            target_set,
        )) => {
            let requirement = Requirement {
                depender: depender.clone(),
                depender_set: depender_set.clone(),
                target: target.clone(),
                target_set: target_set.clone(),
            };
            if !found.contains(&requirement) {
                found.push(requirement);
            }
        }
        DerivationTree::External(_) => {}
        DerivationTree::Derived(derived) => {
            collect_requirements(&derived.cause1, found);
            collect_requirements(&derived.cause2, found);
        }
    }
}

/// `requirements` with the versions of one depending package that have the
/// same requirement on one package merged into one requirement.
fn merge_dependents(requirements: Vec<Requirement>) -> Vec<Requirement> {
    let mut merged: Vec<Requirement> = Vec::new();
    for requirement in requirements {
        let same = merged.iter_mut().find(|r| {
            r.depender == requirement.depender
                && r.target == requirement.target
                && r.target_set == requirement.target_set
        });
        match same {
            Some(same) => same.depender_set = same.depender_set.union(&requirement.depender_set),
            None => merged.push(requirement),
        }
    }
    merged
}

/// The package of the conflict: the package that the deepest derivation in
/// `tree` removes, by combining two causes that both name it. A package with
/// versions is preferred.
fn eliminated(tree: &Tree) -> Option<PackageId> {
    let DerivationTree::Derived(derived) = tree else {
        return None;
    };
    if let Some(found) = eliminated(&derived.cause1).or_else(|| eliminated(&derived.cause2)) {
        return Some(found);
    }
    let first = derived.cause1.packages();
    let second = derived.cause2.packages();
    let mut both: Vec<&PackageId> = first
        .into_iter()
        .filter(|package| second.contains(package) && !derived.terms.contains_key(*package))
        .collect();
    both.sort_by_key(|package| (!package.has_versions(), (*package).clone()));
    both.first().map(|package| (*package).clone())
}

/// The shortest chain of names from `root` to each package that can be
/// reached through `dependencies`, such as `matrix → solvers`. Among chains
/// of one length, the one through the lowest packages wins. A package is
/// named by its `Display`.
pub(crate) fn shortest_chains<T: Ord + Clone + fmt::Display>(
    root: &T,
    dependencies: impl Fn(&T) -> Vec<T>,
) -> BTreeMap<T, Vec<String>> {
    let mut chains = BTreeMap::new();
    chains.insert(root.clone(), vec![root.to_string()]);
    let mut queue = VecDeque::from([root.clone()]);
    while let Some(package) = queue.pop_front() {
        let mut next = dependencies(&package);
        next.sort();
        for target in next {
            if !chains.contains_key(&target) {
                let mut chain: Vec<String> = chains[&package].clone();
                chain.push(target.to_string());
                chains.insert(target.clone(), chain);
                queue.push_back(target);
            }
        }
    }
    chains
}

/// `items` as a list, such as `a`, `a and b` or `a, b and c`.
fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The version requirement of a dependency, if it has one.
pub(super) fn requirement_of(dependency: &Dependency) -> Option<&VersionReq> {
    match dependency {
        Dependency::Index { version }
        | Dependency::Git {
            reference: GitReference::Version(version),
            ..
        } => Some(version),
        _ => None,
    }
}

/// The path of `target` relative to `base`, both absolute and normalized,
/// with `..` where `target` is not inside `base`, and `.` for `base`
/// itself.
fn relative_path(base: &Path, target: &Path) -> PathBuf {
    let base: Vec<Component> = base.components().collect();
    let target: Vec<Component> = target.components().collect();
    let common = base.iter().zip(&target).take_while(|(a, b)| a == b).count();
    let mut relative = PathBuf::new();
    for _ in common..base.len() {
        relative.push("..");
    }
    for component in &target[common..] {
        relative.push(component);
    }
    if relative.as_os_str().is_empty() {
        relative.push(".");
    }
    relative
}
