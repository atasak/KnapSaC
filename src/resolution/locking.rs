//! Keeping `KnapSaC.lock` up to date (see "When the lock file changes" in
//! `doc/design/versions-and-lock-file.md`).
//!
//! [`lock_versions`] reads the lock file under the project lock, checks
//! whether it still fits the `KnapSaC.toml` files of the project, its path
//! dependencies and its locked packages, and chooses again only if it does
//! not, keeping every locked package that still fits. It prints each change
//! and writes the file, or fails with `--locked`. [`update_versions`] is
//! `knapsac update`, which chooses every package again, or only the named
//! ones.

use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use semver::VersionReq;

use super::choice::{Keep, choose_versions, requirement_of};
use super::modules::describe;
use super::{ResolutionError, new_url_locked, not_in_index};
use crate::cache::keys::RepoKey;
use crate::cache::keys::normalized_url;
use crate::cache::package::Lookup;
use crate::cache::{Cache, CacheError, Entry, Revision};
use crate::file_access;
use crate::git::Git;
use crate::index::PackageIndex;
use crate::manifest::configuration::{Dependency, GitReference, Package};
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::PackageName;
use crate::manifest::lock_file::{self, LockFile, PackageKind, Reference, Repository, Source};
use crate::output::Output;
use crate::project::ProjectLock;
use crate::project::dependency::{normalize, path_package};

/// Gives the versions of the build of the project whose `[package]` is
/// `project`, from `KnapSaC.lock`, and changes the lock file only if it no
/// longer fits.
///
/// `project_lock` is the project lock, which the caller takes before it
/// opens `cache`, so that the lock file is read and written by one command
/// at a time. The lock file fits if:
///
/// - every dependency that the project, its path dependencies and its
///   locked packages declare has a package in the lock file with that name,
///   the same source, and a version that fits its requirement, or the same
///   branch or `rev`, where the project decides the source of every name
///   that it declares;
/// - the `dir` of every package from Git is the one that the root
///   `KnapSaC.toml` at its locked commit gives, read from the manifest entry;
/// - the `dependencies` of every package are the names that its
///   `KnapSaC.toml` declares;
/// - every package in the lock file is still needed;
/// - a package is locked with `source = "index"` exactly when a package
///   declares it from the index, where the project decides;
/// - the index gives the locked URL of each package from the index. The
///   index is read from `index` only for a package whose locked version is
///   not in the cache, because only then does the command contact its
///   remote, and a name that it does not list is
///   [`ResolutionError::NotInIndex`].
///
/// If it fits, it is returned unchanged, and the network is only used for
/// manifest entries that are not in the cache. The requirements on packages
/// without versions, which are not checked, are then warned about as
/// [`choose_versions`] does, each once. If it does not, or if there
/// is none, the versions are chosen again with [`choose_versions`], which
/// keeps every locked version that still fits, and fails if the tag of a
/// locked version that it keeps moved or is gone, which only
/// [`update_versions`] accepts. Each change is printed, as
/// `Updating fft v0.3.2 -> v0.3.4`, `Adding window v0.1.0` or
/// `Removing oldfft v0.2.9`, and the new lock file is written.
///
/// A new URL in the index keeps the locked version at the new URL, if its
/// locked tag there still points to the locked commit, and prints
/// `Moving fft <old URL> -> <new URL>`. Another spelling of the locked URL,
/// with the same normalized form, still fits: its spelling is written to
/// the lock file without a message and without checking the tag, or, with
/// `locked`, the lock file is kept as it is.
///
/// With `locked` (`--locked`), a lock file that does not fit is
/// [`ResolutionError::LockedDoesNotFit`], which says what does not fit, a
/// new URL in the index [`ResolutionError::NewUrlLocked`], and a
/// missing one [`ResolutionError::NoLockFile`]. Nothing is written then.
///
/// ```
/// use knapsac::cache::Cache;
/// use knapsac::git::Git;
/// use knapsac::manifest::configuration::Configuration;
/// use knapsac::manifest::lock_file::LockFile;
/// use knapsac::project::ProjectLock;
/// use knapsac::resolution::locking::lock_versions;
/// use knapsac::testing::{TestDir, no_index, no_output};
///
/// let dir = TestDir::new();
/// let toml = "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src\"\n";
/// let file = dir.file("KnapSaC.toml", toml);
/// let project = Configuration::parse(toml, &file).unwrap().package.unwrap();
/// let output = no_output();
/// let project_lock = ProjectLock::take(dir.path(), &output).unwrap();
/// let git = Git::new(&output);
/// let cache = Cache::open(&dir.path().join("cache"), &output).unwrap();
/// let lock = lock_versions(&project_lock, &project, false, &git, &cache, &no_index(), &output).unwrap();
/// assert_eq!(LockFile::read(&dir.path().join("KnapSaC.lock")).unwrap(), Some(lock));
/// ```
pub fn lock_versions(
    project_lock: &ProjectLock,
    project: &Package,
    locked: bool,
    git: &Git,
    cache: &Cache,
    index: &PackageIndex,
    output: &Output,
) -> Result<LockFile, ResolutionError> {
    let project_dir = project_lock.project_dir();
    let path = project_dir.join(lock_file::FILE_NAME);
    let old = LockFile::read(&path).map_err(|error| ResolutionError::LockFile(Box::new(error)))?;
    if let Some(old) = &old {
        let check = FitCheck {
            project_dir: normalize(project_dir),
            project,
            lock: old,
            git,
            cache,
            index,
            output,
            unchecked: RefCell::default(),
            from_index: RefCell::default(),
            new_url: RefCell::default(),
            respelled: RefCell::default(),
        };
        match check.misfit()? {
            None => {
                for warning in check.unchecked.borrow().iter() {
                    output.warning(warning, &[]);
                }
                let respelled = check.respelled.take();
                if locked || respelled.is_empty() {
                    return Ok(old.clone());
                }
                return finish(&path, Some(old), respell(old, respelled), false, output);
            }
            Some(reason) if locked => {
                if let Some(error) = check.new_url.take() {
                    return Err(error);
                }
                return Err(ResolutionError::LockedDoesNotFit {
                    details: vec![
                        reason,
                        "Run `knapsac build` without --locked, and commit the changed KnapSaC.lock."
                            .to_string(),
                    ],
                });
            }
            Some(_) => {}
        }
    } else if locked {
        return Err(ResolutionError::NoLockFile);
    }
    let keep = old.as_ref().map_or(Keep::Nothing, Keep::Fitting);
    let new = choose_versions(project_dir, project, keep, git, cache, index, output)?;
    finish(&path, old.as_ref(), new, false, output)
}

/// `knapsac update [<name>...] [--dry-run]` (see "`knapsac update`" in
/// `doc/design/versions-and-lock-file.md`): chooses the versions of the
/// build of the project whose `[package]` is `project` again, prints each
/// change, as [`lock_versions`] does, and writes `KnapSaC.lock`, unless
/// `dry_run`.
///
/// `project_lock` is the project lock, as for [`lock_versions`], which the
/// command holds also with `dry_run`. Without `names`, every version is
/// chosen again, as if there were no lock file. With `names`, only these
/// packages are chosen again, with the packages that they now need, and
/// every other locked package is offered only its locked version. A
/// conflict then ends with the command that also chooses the locked
/// packages in it again. A locked tag that moved or is gone is accepted
/// only for the packages that are chosen again.
///
/// Each name must be a package in the build: in the lock file, or, without
/// one, in the result. Otherwise it is [`ResolutionError::NotInBuild`], and
/// nothing is written. Naming the project or a path dependency changes
/// nothing.
///
/// ```
/// use knapsac::cache::Cache;
/// use knapsac::git::Git;
/// use knapsac::manifest::configuration::Configuration;
/// use knapsac::project::ProjectLock;
/// use knapsac::resolution::locking::update_versions;
/// use knapsac::testing::{TestDir, no_index, no_output};
///
/// let dir = TestDir::new();
/// let toml = "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src\"\n";
/// let file = dir.file("KnapSaC.toml", toml);
/// let project = Configuration::parse(toml, &file).unwrap().package.unwrap();
/// let output = no_output();
/// let project_lock = ProjectLock::take(dir.path(), &output).unwrap();
/// let git = Git::new(&output);
/// let cache = Cache::open(&dir.path().join("cache"), &output).unwrap();
/// update_versions(&project_lock, &project, &[], true, &git, &cache, &no_index(), &output).unwrap();
/// assert!(!dir.path().join("KnapSaC.lock").exists());
/// ```
#[expect(
    clippy::too_many_arguments,
    reason = "the arguments of `knapsac update`, and what choosing versions reads from"
)]
pub fn update_versions(
    project_lock: &ProjectLock,
    project: &Package,
    names: &[PackageName],
    dry_run: bool,
    git: &Git,
    cache: &Cache,
    index: &PackageIndex,
    output: &Output,
) -> Result<LockFile, ResolutionError> {
    let project_dir = project_lock.project_dir();
    let path = project_dir.join(lock_file::FILE_NAME);
    let old = LockFile::read(&path).map_err(|error| ResolutionError::LockFile(Box::new(error)))?;
    let not_in_build = |lock: &LockFile| {
        names
            .iter()
            .find(|name| !lock.packages.contains_key(*name))
            .map(|name| ResolutionError::NotInBuild {
                name: name.clone(),
                project: project.name.clone(),
            })
    };
    if let Some(error) = old.as_ref().and_then(not_in_build) {
        return Err(error);
    }
    let again: BTreeSet<PackageName> = names.iter().cloned().collect();
    let keep = match &old {
        Some(old) if !names.is_empty() => Keep::AllBut(old, &again),
        _ => Keep::Nothing,
    };
    let new = choose_versions(project_dir, project, keep, git, cache, index, output)?;
    if old.is_none()
        && let Some(error) = not_in_build(&new)
    {
        return Err(error);
    }
    finish(&path, old.as_ref(), new, dry_run, output)
}

/// Prints each change from `old` to `new`, and writes `new` to `path` if it
/// differs from `old`, unless `dry_run`.
fn finish(
    path: &Path,
    old: Option<&LockFile>,
    new: LockFile,
    dry_run: bool,
    output: &Output,
) -> Result<LockFile, ResolutionError> {
    print_changes(old, &new, output);
    if !dry_run && old != Some(&new) {
        new.write(path)
            .map_err(|error| ResolutionError::LockFile(Box::new(error)))?;
    }
    Ok(new)
}

/// `lock` with the URL of each package in `respelled` replaced by the
/// spelling that the index gives, which is the same repository.
fn respell(lock: &LockFile, respelled: Vec<(PackageName, GitUrl)>) -> LockFile {
    let mut lock = lock.clone();
    for (name, url) in respelled {
        if let Some(entry) = lock.packages.get_mut(&name)
            && let PackageKind::Repository(repository) = &mut entry.kind
        {
            repository.git = url;
        }
    }
    lock
}

/// Checks whether a lock file fits.
struct FitCheck<'a> {
    /// The project's directory, without `.` and `..`.
    project_dir: PathBuf,
    project: &'a Package,
    lock: &'a LockFile,
    git: &'a Git<'a>,
    cache: &'a Cache,
    index: &'a PackageIndex,
    output: &'a Output,
    /// The warnings for the requirements that are not checked, each once,
    /// in the order in which they were found.
    unchecked: RefCell<Vec<String>>,
    /// The names that a package declares from the index, where the project
    /// decides.
    from_index: RefCell<BTreeSet<PackageName>>,
    /// The error of `--locked` when the index gives a new URL, which is
    /// what does not fit.
    new_url: RefCell<Option<ResolutionError>>,
    /// The packages from the index for which it gives another spelling of
    /// the locked URL, with that spelling. They still fit.
    respelled: RefCell<Vec<(PackageName, GitUrl)>>,
}

/// A package whose declarations are checked: its `[package]`, and the
/// directory that relative paths in it start from, which only the project
/// and path dependencies have.
struct Declaring {
    name: PackageName,
    package: Package,
    dir: Option<PathBuf>,
}

/// What a declaration of a dependency expects in the lock file.
enum Expected<'d> {
    Project,
    /// A package from the index, with its requirement.
    Index(&'d VersionReq),
    /// A path dependency: its directory, without `.` and `..`, and the
    /// directory and path of the declaration.
    Path {
        dir: PathBuf,
        declared_in: &'d Path,
        path: &'d Path,
    },
    /// A package from Git: the normalized URL and what it uses.
    Git(String, &'d GitReference),
}

impl FitCheck<'_> {
    /// Why the lock file does not fit, or `None` if it fits.
    fn misfit(&self) -> Result<Option<String>, ResolutionError> {
        let project_name = &self.project.name;
        match self.lock.packages.get(project_name) {
            Some(entry) if entry.kind == PackageKind::Project => {}
            _ => {
                return Ok(Some(format!(
                    "KnapSaC.lock is not that of the project {project_name}"
                )));
            }
        }
        let mut seen = BTreeSet::from([project_name.clone()]);
        let mut queue = VecDeque::from([Declaring {
            name: project_name.clone(),
            package: self.project.clone(),
            dir: Some(self.project_dir.clone()),
        }]);
        while let Some(declaring) = queue.pop_front() {
            for (name, dependency) in &declaring.package.dependencies {
                if let Some(reason) = self.check_dependency(&declaring, name, dependency)? {
                    return Ok(Some(reason));
                }
                if seen.insert(name.clone()) {
                    match self.read(&declaring, name, dependency)? {
                        Ok(next) => queue.push_back(next),
                        Err(reason) => return Ok(Some(reason)),
                    }
                }
            }
            let declared: BTreeSet<&PackageName> = declaring.package.dependencies.keys().collect();
            let locked: BTreeSet<&PackageName> = self.lock.packages[&declaring.name]
                .dependencies
                .iter()
                .collect();
            if declared != locked {
                return Ok(Some(format!(
                    "the dependencies of {} in KnapSaC.lock are not those that its KnapSaC.toml declares",
                    describe(self.lock, &declaring.name)
                )));
            }
        }
        if let Some(unused) = self.lock.packages.keys().find(|name| !seen.contains(*name)) {
            return Ok(Some(format!(
                "{} in KnapSaC.lock is no longer needed",
                describe(self.lock, unused)
            )));
        }
        let from_index = self.from_index.borrow();
        let stale = self.lock.packages.iter().find(|(name, entry)| {
            matches!(&entry.kind, PackageKind::Repository(repository)
                if repository.source == Source::Index && !from_index.contains(*name))
        });
        if let Some((name, _)) = stale {
            return Ok(Some(format!(
                "{} is from the index in KnapSaC.lock, but no package declares it from the index",
                describe(self.lock, name)
            )));
        }
        Ok(None)
    }

    /// What the declaration `dependency` of `name` in `declaring` expects:
    /// the project for the project's name, and the project's own
    /// declaration for a name that the project declares.
    fn expected<'d>(
        &'d self,
        declaring: &'d Declaring,
        name: &PackageName,
        dependency: &'d Dependency,
    ) -> Result<Expected<'d>, ResolutionError> {
        if *name == self.project.name {
            return Ok(Expected::Project);
        }
        let (dependency, declared_in) = match self.project.dependencies.get(name) {
            Some(declared) if declaring.name != self.project.name => {
                (declared, Some(self.project_dir.as_path()))
            }
            _ => (dependency, declaring.dir.as_deref()),
        };
        match dependency {
            Dependency::Index { version } => Ok(Expected::Index(version)),
            Dependency::Git { url, reference } => Ok(Expected::Git(normalized_url(url), reference)),
            Dependency::RelativePath(path) | Dependency::AbsolutePath(path) => {
                let declared_in =
                    declared_in.expect("only the project and path dependencies have paths");
                Ok(Expected::Path {
                    dir: normalize(&declared_in.join(path)),
                    declared_in,
                    path,
                })
            }
        }
    }

    /// Why the lock file's package `name` does not fit the declaration
    /// `dependency` in `declaring`, or `None` if it fits.
    fn check_dependency(
        &self,
        declaring: &Declaring,
        name: &PackageName,
        dependency: &Dependency,
    ) -> Result<Option<String>, ResolutionError> {
        let depender = describe(self.lock, &declaring.name);
        let Some(entry) = self.lock.packages.get(name) else {
            return Ok(Some(format!(
                "{depender} depends on {name}, which KnapSaC.lock does not have"
            )));
        };
        let other_source = || {
            Some(format!(
                "{depender} depends on {name} from another source than the one in KnapSaC.lock"
            ))
        };
        let fits = match (self.expected(declaring, name, dependency)?, &entry.kind) {
            (Expected::Project, PackageKind::Project) => true,
            (Expected::Index(requirement), PackageKind::Repository(repository)) => {
                self.from_index.borrow_mut().insert(name.clone());
                if repository.source != Source::Index
                    || !matches!(repository.reference, Reference::Version { .. })
                {
                    return Ok(other_source());
                }
                if let Some(reason) = self.moved(&depender, name, requirement, repository)? {
                    return Ok(Some(reason));
                }
                true
            }
            (Expected::Path { dir, .. }, PackageKind::RelativePath(path)) => {
                normalize(&self.project_dir.join(path)) == dir
            }
            (Expected::Path { dir, .. }, PackageKind::AbsolutePath(path)) => {
                normalize(Path::new(path)) == dir
            }
            // A package from the index is the same source as a Git
            // dependency on its URL.
            (Expected::Git(key, reference), PackageKind::Repository(repository)) => {
                normalized_url(&repository.git) == key
                    && match (reference, &repository.reference) {
                        (GitReference::Version(_), Reference::Version { .. }) => true,
                        (GitReference::Branch(branch), Reference::Branch(locked)) => {
                            branch == locked
                        }
                        (GitReference::Rev(commit), Reference::Rev) => *commit == repository.commit,
                        _ => false,
                    }
            }
            _ => false,
        };
        if !fits {
            return Ok(other_source());
        }
        let Some(requirement) = requirement_of(dependency) else {
            return Ok(None);
        };
        let source = match &entry.kind {
            PackageKind::Repository(Repository {
                reference: Reference::Version { version, .. },
                ..
            }) => {
                return Ok((!requirement.matches(version)).then(|| {
                    format!(
                        "{depender} requires {name} {requirement}, but KnapSaC.lock has {name} {version}"
                    )
                }));
            }
            PackageKind::Project => None,
            PackageKind::RelativePath(path) | PackageKind::AbsolutePath(path) => {
                Some(format!("from {path}"))
            }
            PackageKind::Repository(repository) => Some(match &repository.reference {
                Reference::Branch(branch) => format!("from {}, branch {branch}", repository.git),
                _ => format!("from {}, commit {}", repository.git, repository.commit),
            }),
        };
        let reason = match source {
            None => format!("{name} is the project"),
            Some(source) => format!("{} uses {name} {source}", self.project.name),
        };
        let warning =
            format!("{depender} requires {name} {requirement}, which is not checked: {reason}");
        let mut unchecked = self.unchecked.borrow_mut();
        if !unchecked.contains(&warning) {
            unchecked.push(warning);
        }
        Ok(None)
    }

    /// Why the locked package `name` from the index, which `depender`
    /// declares with `requirement`, does not fit because the index gives
    /// another URL than the lock file, or `None` if it fits.
    ///
    /// The index is only read when the command contacts the remote, which
    /// is when the source entry of the locked commit is not in the cache. A
    /// name that the index does not list is
    /// [`ResolutionError::NotInIndex`]. A new URL also keeps the error of
    /// `--locked` in `new_url`.
    fn moved(
        &self,
        depender: &str,
        name: &PackageName,
        requirement: &VersionReq,
        repository: &Repository,
    ) -> Result<Option<String>, ResolutionError> {
        let source = Entry::source(&RepoKey::new(&repository.git), &repository.commit);
        if file_access::exists(&self.cache.entry_path(&source)).map_err(CacheError::from)? {
            return Ok(None);
        }
        let index_error = |error| ResolutionError::Index(Box::new(error));
        let index = self
            .index
            .get(self.cache, self.output)
            .map_err(index_error)?;
        let Some(url) = index.git(name).map_err(index_error)? else {
            return Err(not_in_index(
                name,
                self.index.location_text(),
                depender,
                requirement,
            ));
        };
        if normalized_url(url) == normalized_url(&repository.git) {
            if url != &repository.git {
                self.respelled
                    .borrow_mut()
                    .push((name.clone(), url.clone()));
            }
            return Ok(None);
        }
        *self.new_url.borrow_mut() =
            Some(new_url_locked(name, repository.git.as_str(), url.as_str()));
        Ok(Some(format!(
            "the index gives a new URL for {name}: {url} instead of {}",
            repository.git
        )))
    }

    /// Reads the `KnapSaC.toml` of the locked package `name`, which
    /// `declaring` declares as `dependency`: from disk for a path dependency,
    /// and from the manifest entry of its locked commit for a package from
    /// Git, whose `dir` must be the one that the root `KnapSaC.toml` gives.
    /// The inner `Err` says why the lock file does not fit.
    fn read(
        &self,
        declaring: &Declaring,
        name: &PackageName,
        dependency: &Dependency,
    ) -> Result<Result<Declaring, String>, ResolutionError> {
        let repository = match &self.lock.packages[name].kind {
            PackageKind::Project => unreachable!("the project is never read again"),
            PackageKind::Repository(repository) => repository,
            PackageKind::RelativePath(_) | PackageKind::AbsolutePath(_) => {
                let Expected::Path {
                    dir,
                    declared_in,
                    path,
                } = self.expected(declaring, name, dependency)?
                else {
                    unreachable!("a path dependency fits only a path declaration")
                };
                let read = path_package(declared_in, name, path)
                    .map_err(|error| ResolutionError::Dependency(Box::new(error)))?;
                return Ok(Ok(Declaring {
                    name: name.clone(),
                    package: read.package,
                    dir: Some(dir),
                }));
            }
        };
        let revision = revision(repository);
        let url = &repository.git;
        match self
            .cache
            .git_package(self.git, url, &revision, name, self.output)
        {
            Ok(Lookup::Found(found)) if found.dir == repository.dir => Ok(Ok(Declaring {
                name: name.clone(),
                package: found.package,
                dir: None,
            })),
            Ok(Lookup::Found(found)) => Ok(Err(format!(
                "KnapSaC.lock has {name} in {}, but {url} at {revision} has it in {}",
                repository.dir, found.dir
            ))),
            Ok(Lookup::NotInVersion(reason)) => Ok(Err(format!(
                "{url} at {revision} does not give the package {name}: {reason}"
            ))),
            Err(error @ CacheError::UnversionedDependency { .. }) => Ok(Err(error.to_string())),
            Err(error) => Err(error.into()),
        }
    }
}

/// The locked tag and commit of a package from Git, or only the commit for
/// a branch or a `rev`.
fn revision(repository: &Repository) -> Revision {
    match &repository.reference {
        Reference::Version { tag, .. } => Revision::Tag {
            tag: tag.clone(),
            commit: repository.commit.clone(),
        },
        Reference::Branch(_) | Reference::Rev => Revision::Commit(repository.commit.clone()),
    }
}

/// Prints each change from `old` to `new` of a package from the index or
/// Git: `Updating`, `Adding` or `Removing`, with the package's version, or
/// its branch and commit, and `Moving` with both URLs for a package from the
/// index whose repository moved. A URL with the same normalized form is the
/// same repository, so another spelling of it prints nothing.
fn print_changes(old: Option<&LockFile>, new: &LockFile, output: &Output) {
    let repository =
        |lock: Option<&LockFile>, name: &PackageName| match &lock?.packages.get(name)?.kind {
            PackageKind::Repository(repository) => Some(repository.clone()),
            _ => None,
        };
    let mut names: BTreeSet<&PackageName> = new.packages.keys().collect();
    if let Some(old) = old {
        names.extend(old.packages.keys());
    }
    for name in names {
        match (repository(old, name), repository(Some(new), name)) {
            (None, Some(added)) => output.status("Adding", format!("{name} {}", short(&added))),
            (Some(removed), None) => {
                output.status("Removing", format!("{name} {}", short(&removed)))
            }
            (Some(mut before), Some(after)) => {
                // Another spelling of the same URL is the same repository,
                // and no change.
                if normalized_url(&before.git) == normalized_url(&after.git) {
                    before.git = after.git.clone();
                } else if before.source == Source::Index && after.source == Source::Index {
                    output.status("Moving", format!("{name} {} -> {}", before.git, after.git));
                    before.git = after.git.clone();
                }
                if (&before.git, &before.reference, &before.commit)
                    != (&after.git, &after.reference, &after.commit)
                {
                    output.status("Updating", format!("{name} {}", change(&before, &after)));
                }
            }
            _ => {}
        }
    }
}

/// A locked package from Git, such as `v0.3.2`, `main 5d2b8f1e` or
/// `5d2b8f1e`.
fn short(repository: &Repository) -> String {
    let commit = &repository.commit.as_str()[..8];
    match &repository.reference {
        Reference::Version { version, .. } => format!("v{version}"),
        Reference::Branch(branch) => format!("{branch} {commit}"),
        Reference::Rev => commit.to_string(),
    }
}

/// The change of a locked package from Git, such as `v0.3.2 -> v0.3.4`,
/// `main 5d2b8f1e -> 0a9c7e5b`, `v0.3.2 5d2b8f1e -> 0a9c7e5b` for a
/// moved tag, or `v1.0.0 (tag v1.0.0 -> fft-v1.0.0)` for another tag on the
/// same commit.
fn change(before: &Repository, after: &Repository) -> String {
    let commits = || {
        format!(
            "{} -> {}",
            &before.commit.as_str()[..8],
            &after.commit.as_str()[..8]
        )
    };
    match (&before.reference, &after.reference) {
        (Reference::Branch(old), Reference::Branch(new)) if old == new => {
            format!("{old} {}", commits())
        }
        (Reference::Version { version: old, .. }, Reference::Version { version: new, .. })
            if old == new && before.git == after.git && before.commit != after.commit =>
        {
            format!("v{old} {}", commits())
        }
        (
            Reference::Version {
                version: old,
                tag: old_tag,
            },
            Reference::Version { version: new, tag },
        ) if old == new && before.git == after.git && old_tag != tag => {
            format!("v{old} (tag {old_tag} -> {tag})")
        }
        _ if short(before) == short(after) => format!("{} -> {}", before.git, after.git),
        _ => format!("{} -> {}", short(before), short(after)),
    }
}
