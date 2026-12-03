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

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use pubgrub::{
    Dependencies, DependencyConstraints, DependencyProvider, PackageResolutionStatistics,
    PubGrubError, Ranges,
};
use semver::{Version, VersionReq};

use super::ResolutionError;
use super::tags::Releases;
use crate::cache::keys::normalized_url;
use crate::cache::package::{GitPackage, Lookup};
use crate::cache::{Cache, Revision};
use crate::git::Git;
use crate::manifest::configuration::{Dependency, GitReference, Package};
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::{Commit, PackageName, RefName};
use crate::manifest::lock_file::{self, LockFile, LockedPackage, PackageKind, Repository};
use crate::output::Output;
use crate::project::dependency::path_package;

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
}

/// The real repositories, through `git` and the central cache.
struct GitRepositories<'a> {
    releases: Releases<'a>,
    git: &'a Git<'a>,
    cache: &'a Cache,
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
}

/// Chooses a version of each package that the project in `project_dir`,
/// whose `[package]` is `project`, needs, and returns the choice as the
/// contents of a lock file.
///
/// The versions of a Git package are its tags (see [`Releases`]). The
/// highest version that fits all requirements is chosen, with
/// backtracking, and a version in `locked` is preferred while it fits. A
/// branch in `locked` keeps its locked commit. The project decides the
/// source of every name that it declares (see "Where a package comes from"
/// in `doc/design/versions-and-lock-file.md`). After a successful choice, it
/// warns about each requirement that is not checked, of a package in the
/// result.
///
/// No choice is [`ResolutionError::Conflict`], and two sources for one name
/// in the result [`ResolutionError::TwoSources`]. A dependency from the
/// package index is [`ResolutionError::IndexNotSupported`].
///
/// ```
/// use knapsac::cache::Cache;
/// use knapsac::git::Git;
/// use knapsac::manifest::configuration::Configuration;
/// use knapsac::manifest::identifiers::PackageName;
/// use knapsac::manifest::lock_file::{PackageKind, Reference};
/// use knapsac::resolution::choice::choose_versions;
/// use knapsac::testing::{TestDir, no_output};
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
/// let lock = choose_versions(dir.path(), &project, None, &git, &cache, &output).unwrap();
/// let fft = &lock.packages[&PackageName::new("fft").unwrap()];
/// let PackageKind::Repository(repository) = &fft.kind else { panic!("fft is from Git") };
/// let Reference::Version { version, .. } = &repository.reference else { panic!("a version") };
/// assert_eq!(version.to_string(), "1.0.0");
/// ```
pub fn choose_versions(
    project_dir: &Path,
    project: &Package,
    locked: Option<&LockFile>,
    git: &Git,
    cache: &Cache,
    output: &Output,
) -> Result<LockFile, ResolutionError> {
    let repositories = GitRepositories {
        releases: Releases::new(git, cache, output),
        git,
        cache,
        output,
    };
    choose_with(&repositories, project_dir, project, locked, output)
}

/// [`choose_versions`] with the Git packages from `repositories`.
pub(crate) fn choose_with<R: Repositories>(
    repositories: &R,
    project_dir: &Path,
    project: &Package,
    locked: Option<&LockFile>,
    output: &Output,
) -> Result<LockFile, ResolutionError> {
    let provider = Provider {
        repositories,
        project_dir: normalize(project_dir),
        project,
        locked,
        urls: RefCell::default(),
        versions: RefCell::default(),
        found: RefCell::default(),
        paths: RefCell::default(),
        dependencies: RefCell::default(),
        unchecked: RefCell::default(),
    };
    let root = PackageId {
        name: project.name.clone(),
        source: PackageSource::Project,
    };
    let selected: BTreeMap<PackageId, Version> =
        match pubgrub::resolve(&provider, root.clone(), no_version()) {
            Ok(selected) => selected.into_iter().collect(),
            Err(PubGrubError::NoSolution(tree)) => {
                // 14I7 turns the tree into the report of the design.
                return Err(ResolutionError::Conflict {
                    tree: Box::new(tree),
                });
            }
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
    locked: Option<&'a LockFile>,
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
    /// The requirements that are not checked: the package and version that
    /// has the requirement, and the warning.
    unchecked: RefCell<Vec<(PackageId, Version, String)>>,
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

    /// The locked version first, if it is in `range`, then the others from
    /// the highest down, skipping the versions that are not valid.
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
        let requirement =
            match requirement_text(dependency) {
                Some(text) => Some(VersionReq::parse(text).map_err(|source| {
                    ResolutionError::Requirement {
                        depender: self.describe(depender, version),
                        name: name.clone(),
                        requirement: text.to_string(),
                        source: Box::new(source),
                    }
                })?),
                None => None,
            };
        let is_project = depender.source == PackageSource::Project;
        let target = if *name == self.project.name {
            PackageId {
                name: name.clone(),
                source: PackageSource::Project,
            }
        } else {
            match self.project.dependencies.get(name) {
                Some(declared) if !is_project => {
                    self.source_of(depender, version, Some(&self.project_dir), name, declared)?
                }
                _ => self.source_of(depender, version, declared_in, name, dependency)?,
            }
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
        let set = match requirement {
            Some(requirement) => versions
                .iter()
                .filter(|v| requirement.matches(v))
                .fold(Ranges::empty(), |set, v| {
                    set.union(&Ranges::singleton(v.clone()))
                }),
            None => Ranges::full(),
        };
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
            Dependency::Index { .. } => {
                return Err(ResolutionError::IndexNotSupported {
                    depender: self.describe(depender, version),
                    name: name.clone(),
                });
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

    /// The known versions of `package`, listed once.
    fn known_versions(&self, package: &PackageId) -> Result<Rc<[Version]>, ResolutionError> {
        if let Some(versions) = self.versions.borrow().get(package) {
            return Ok(versions.clone());
        }
        let versions: Rc<[Version]> = self
            .repositories
            .versions(&self.url(package), &package.name)?
            .into();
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

    /// The locked package called `name` from the repository with the
    /// normalized URL `key`, if any.
    fn locked_repository(&self, name: &PackageName, key: &str) -> Option<&Repository> {
        let locked = self.locked?.packages.get(name)?;
        match &locked.kind {
            PackageKind::Repository(repository) if normalized_url(&repository.git) == key => {
                Some(repository)
            }
            _ => None,
        }
    }

    /// The locked version of a package with versions, if any.
    fn locked_version(&self, package: &PackageId) -> Option<Version> {
        let PackageSource::Git { key, .. } = &package.source else {
            return None;
        };
        match &self.locked_repository(&package.name, key)?.reference {
            lock_file::Reference::Version { version, .. } => Some(version.clone()),
            _ => None,
        }
    }

    /// The locked commit of the branch `branch` of the package `name`, if
    /// any.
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
            let chain = chains
                .iter()
                .filter(|(depender, _)| {
                    let key = ((*depender).clone(), selected[*depender].clone());
                    self.dependencies.borrow()[&key].contains(package)
                })
                .map(|(_, chain)| chain)
                .min_by_key(|chain| (chain.len(), chain.join(" → ")))
                .expect("a package in the result is a dependency of another");
            details.push(format!(
                "{} depends on {name} {}",
                chain.join(" → "),
                self.describe_source(package)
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
        let mut chains = BTreeMap::new();
        chains.insert(root.clone(), vec![root.name.to_string()]);
        let mut queue = VecDeque::from([root.clone()]);
        while let Some(package) = queue.pop_front() {
            let key = (package.clone(), selected[&package].clone());
            let mut next: Vec<&PackageId> = dependencies[&key].iter().collect();
            next.sort();
            for target in next {
                if !chains.contains_key(target) {
                    let mut chain = chains[&package].clone();
                    chain.push(target.name.to_string());
                    chains.insert(target.clone(), chain);
                    queue.push_back(target.clone());
                }
            }
        }
        chains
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
                    PackageKind::Repository(Repository {
                        source: lock_file::Source::Git,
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

/// The version requirement of a dependency, if it has one.
fn requirement_text(dependency: &Dependency) -> Option<&str> {
    match dependency {
        Dependency::Index { version }
        | Dependency::Git {
            reference: GitReference::Version(version),
            ..
        } => Some(version),
        _ => None,
    }
}

/// `path` without `.` and `..`, which remove the part before them, as text.
fn normalize(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other),
        }
    }
    normalized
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
