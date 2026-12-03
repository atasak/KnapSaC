//! Keeping `KnapSaC.lock` up to date (see "When the lock file changes" in
//! `doc/design/versions-and-lock-file.md`).
//!
//! [`lock_versions`] reads the lock file under the project lock, checks
//! whether it still fits the `KnapSaC.toml` files of the project, its path
//! dependencies and its locked packages, and chooses again only if it does
//! not, keeping every locked package that still fits. It prints each change
//! and writes the file, or fails with `--locked`.

use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use semver::VersionReq;

use super::ResolutionError;
use super::choice::{choose_versions, normalize, requirement_text};
use super::modules::describe;
use crate::cache::keys::normalized_url;
use crate::cache::package::Lookup;
use crate::cache::{Cache, CacheError, Revision};
use crate::git::Git;
use crate::manifest::configuration::{Dependency, GitReference, Package};
use crate::manifest::identifiers::PackageName;
use crate::manifest::lock_file::{self, LockFile, PackageKind, Reference, Repository, Source};
use crate::output::Output;
use crate::project::ProjectLock;
use crate::project::dependency::path_package;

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
/// - every package in the lock file is still needed.
///
/// If it fits, it is returned unchanged, and the network is only used for
/// manifest entries that are not in the cache. If it does not, or if there
/// is none, the versions are chosen again with [`choose_versions`], which
/// keeps every locked version that still fits. Each change is printed, as
/// `Updating fft v0.3.2 -> v0.3.4`, `Adding window v0.1.0` or
/// `Removing oldfft v0.2.9`, and the new lock file is written.
///
/// With `locked` (`--locked`), a lock file that does not fit is
/// [`ResolutionError::LockedDoesNotFit`], which says what does not fit, and a
/// missing one [`ResolutionError::NoLockFile`]. Nothing is written then.
///
/// ```
/// use knapsac::cache::Cache;
/// use knapsac::git::Git;
/// use knapsac::manifest::configuration::Configuration;
/// use knapsac::manifest::lock_file::LockFile;
/// use knapsac::project::ProjectLock;
/// use knapsac::resolution::locking::lock_versions;
/// use knapsac::testing::{TestDir, no_output};
///
/// let dir = TestDir::new();
/// let toml = "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src\"\n";
/// let file = dir.file("KnapSaC.toml", toml);
/// let project = Configuration::parse(toml, &file).unwrap().package.unwrap();
/// let output = no_output();
/// let project_lock = ProjectLock::take(dir.path(), &output).unwrap();
/// let git = Git::new(&output);
/// let cache = Cache::open(&dir.path().join("cache"), &output).unwrap();
/// let lock = lock_versions(&project_lock, &project, false, &git, &cache, &output).unwrap();
/// assert_eq!(LockFile::read(&dir.path().join("KnapSaC.lock")).unwrap(), Some(lock));
/// ```
pub fn lock_versions(
    project_lock: &ProjectLock,
    project: &Package,
    locked: bool,
    git: &Git,
    cache: &Cache,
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
            output,
        };
        match check.misfit()? {
            None => return Ok(old.clone()),
            Some(reason) if locked => {
                return Err(ResolutionError::LockedDoesNotFit {
                    details: vec![
                        reason,
                        "Run `knapsac build` without --locked, and add KnapSaC.lock to Git."
                            .to_string(),
                    ],
                });
            }
            Some(_) => {}
        }
    } else if locked {
        return Err(ResolutionError::NoLockFile);
    }
    // Until 14I9, a locked tag that moved or is gone is not noticed here,
    // when choosing again.
    let new = choose_versions(project_dir, project, old.as_ref(), git, cache, output)?;
    print_changes(old.as_ref(), &new, output);
    if old.as_ref() != Some(&new) {
        new.write(&path)
            .map_err(|error| ResolutionError::LockFile(Box::new(error)))?;
    }
    Ok(new)
}

/// Checks whether a lock file fits.
struct FitCheck<'a> {
    /// The project's directory, without `.` and `..`.
    project_dir: PathBuf,
    project: &'a Package,
    lock: &'a LockFile,
    git: &'a Git<'a>,
    cache: &'a Cache,
    output: &'a Output,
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
            Dependency::Index { .. } => Err(ResolutionError::IndexNotSupported {
                depender: describe(self.lock, &declaring.name),
                name: name.clone(),
            }),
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
            (Expected::Path { dir, .. }, PackageKind::RelativePath(path)) => {
                normalize(&self.project_dir.join(path)) == dir
            }
            (Expected::Path { dir, .. }, PackageKind::AbsolutePath(path)) => {
                normalize(Path::new(path)) == dir
            }
            (Expected::Git(key, reference), PackageKind::Repository(repository)) => {
                repository.source == Source::Git
                    && normalized_url(&repository.git) == key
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
        let (Some(text), PackageKind::Repository(repository)) =
            (requirement_text(dependency), &entry.kind)
        else {
            return Ok(None);
        };
        let Reference::Version { version, .. } = &repository.reference else {
            return Ok(None);
        };
        let requirement =
            VersionReq::parse(text).map_err(|source| ResolutionError::Requirement {
                depender: depender.clone(),
                name: name.clone(),
                requirement: text.to_string(),
                source: Box::new(source),
            })?;
        if requirement.matches(version) {
            Ok(None)
        } else {
            Ok(Some(format!(
                "{depender} requires {name} {requirement}, but KnapSaC.lock has {name} {version}"
            )))
        }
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
/// its branch and commit.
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
            (Some(before), Some(after))
                if (&before.git, &before.reference, &before.commit)
                    != (&after.git, &after.reference, &after.commit) =>
            {
                output.status("Updating", format!("{name} {}", change(&before, &after)))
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

/// The change of a locked package from Git, such as `v0.3.2 -> v0.3.4` or
/// `main 5d2b8f1e -> 0a9c7e5b`.
fn change(before: &Repository, after: &Repository) -> String {
    match (&before.reference, &after.reference) {
        (Reference::Branch(old), Reference::Branch(new)) if old == new => format!(
            "{old} {} -> {}",
            &before.commit.as_str()[..8],
            &after.commit.as_str()[..8]
        ),
        _ if short(before) == short(after) => format!("{} -> {}", before.git, after.git),
        _ => format!("{} -> {}", short(before), short(after)),
    }
}
