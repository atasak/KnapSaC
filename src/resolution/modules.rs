//! The modules of the packages in a build (see "A module in two packages" in
//! `doc/design/versions-and-lock-file.md`).
//!
//! [`check_modules`] runs on every build, after the versions are chosen or
//! the lock file is found to fit, because a path dependency can get a new
//! module while the lock file still fits. It finds the modules of every
//! package in the lock file, from its library, and fails if two packages
//! contain a module with the same name, compared without case, or if a
//! dependency has no library. [`check_found_modules`] then fails if one of
//! these modules has the name of a module that `sac2c` finds itself (see "A
//! module that `sac2c` finds itself" there).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::ResolutionError;
use super::choice::shortest_chains;
use crate::cache::package::{GitPackage, Lookup};
use crate::cache::{Cache, Revision};
use crate::git::Git;
use crate::manifest::configuration::{Package, PackagePath};
use crate::manifest::identifiers::{ModuleName, PackageName};
use crate::manifest::lock_file::{LockFile, PackageKind, Reference};
use crate::output::Output;
use crate::project::dependency::path_package;
use crate::project::library::find_modules;
use crate::sac2c::{FoundModule, FoundModules};

/// A package in a build, with its modules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPackage {
    /// The package's directory: the project's, a path dependency's, or its
    /// directory in the source entry of its commit in the central cache.
    pub dir: PathBuf,
    /// The package, from its `KnapSaC.toml`.
    pub package: Package,
    /// The modules of its library, with their files relative to `dir`.
    pub modules: BTreeMap<ModuleName, PackagePath>,
}

/// Finds the modules of every package in `lock`, the versions chosen for the
/// project in `project_dir`, whose `[package]` is `project`, and checks them.
///
/// Every package other than the project must have a library, or the result
/// is [`ResolutionError::NoLibrary`], with the shortest chain of packages
/// from the project that depends on it. This is checked from the
/// `KnapSaC.toml` of each package, before any source code is downloaded.
/// Then the source code of every package from Git is downloaded into the
/// central cache, if it is not there yet, and its use is recorded. Two
/// packages with a module of the same name, compared without case, are
/// [`ResolutionError::ModuleClash`], with the design's chains and
/// suggestions.
///
/// ```
/// use knapsac::cache::Cache;
/// use knapsac::git::Git;
/// use knapsac::manifest::configuration::Configuration;
/// use knapsac::manifest::identifiers::PackageName;
/// use knapsac::resolution::choice::{Keep, choose_versions};
/// use knapsac::resolution::modules::check_modules;
/// use knapsac::testing::{TestDir, no_index, no_output};
///
/// let dir = TestDir::new();
/// let fft = "[package]\nname = \"fft\"\n\n[library]\ndirs = \"src\"\n";
/// let remote = dir.bare_remote("fft", &[("KnapSaC.toml", fft), ("src/Fft.sac", "module Fft;")]);
/// dir.tag(&remote, "v1.0.0", false);
/// let toml = format!(
///     "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src\"\n\n[dependencies]\nfft = {{ git = \"{}\", version = \"1\" }}\n",
///     remote.display()
/// );
/// knapsac::file_access::create_dir_all(&dir.path().join("src")).unwrap();
/// knapsac::file_access::write(&dir.path().join("src/Matrix.sac"), "module Matrix;").unwrap();
/// let project = Configuration::parse(&toml, &dir.path().join("KnapSaC.toml")).unwrap();
/// let project = project.package.unwrap();
/// let output = no_output();
/// let git = Git::new(&output);
/// let cache = Cache::open(&dir.path().join("cache"), &output).unwrap();
/// let lock = choose_versions(dir.path(), &project, Keep::Nothing, &git, &cache, &no_index(), &output).unwrap();
/// let packages = check_modules(dir.path(), &project, &lock, &git, &cache, &output).unwrap();
/// let fft = &packages[&PackageName::new("fft").unwrap()];
/// assert_eq!(fft.modules[&"Fft".parse().unwrap()].as_str(), "src/Fft.sac");
/// ```
pub fn check_modules(
    project_dir: &Path,
    project: &Package,
    lock: &LockFile,
    git: &Git,
    cache: &Cache,
    output: &Output,
) -> Result<BTreeMap<PackageName, BuildPackage>, ResolutionError> {
    let chain = chains(project, lock);
    // The packages nearest to the project first, so that an error names the
    // nearest one.
    let mut names: Vec<&PackageName> = lock.packages.keys().collect();
    names.sort_by_key(|name| (chain(name).len(), *name));

    let mut found = Vec::new();
    for name in names {
        let read = read_package(project_dir, project, lock, name, git, cache, output)?;
        if *name != project.name && read.package.library.is_none() {
            let mut depender = chain(name);
            depender.pop();
            return Err(ResolutionError::NoLibrary {
                package: describe(lock, name),
                details: vec![format!("{} depends on {name}", depender.join(" → "))],
            });
        }
        found.push((name, read));
    }

    let mut packages = BTreeMap::new();
    for (name, read) in found {
        let dir = match read.source {
            Source::Dir(dir) => dir,
            Source::Git(git_package) => cache.git_source(git, &git_package, output)?,
        };
        let modules = find_modules(&dir, &read.package)
            .map_err(|error| ResolutionError::Library(Box::new(error)))?;
        packages.insert(
            name.clone(),
            BuildPackage {
                dir,
                package: read.package,
                modules,
            },
        );
    }
    check_clashes(lock, &packages, &chain)?;
    Ok(packages)
}

/// The shortest chain of packages in `lock` from the project to each
/// package, such as `["matrix", "solvers", "fft"]`.
fn chains(project: &Package, lock: &LockFile) -> impl Fn(&PackageName) -> Vec<String> {
    let chains = shortest_chains(&project.name, |name| {
        lock.packages
            .get(name)
            .map(|package| package.dependencies.iter().cloned().collect())
            .unwrap_or_default()
    });
    move |name: &PackageName| {
        chains
            .get(name)
            .cloned()
            .unwrap_or_else(|| vec![name.to_string()])
    }
}

/// Fails if a module of a package in `packages`, which [`check_modules`]
/// found for the project `project` with the versions `lock`, also in the
/// project itself, has the name of a module that `sac2c` finds itself
/// (`found`, from [`Sac2c::found_modules`](crate::sac2c::Sac2c::found_modules)),
/// compared without case (see "A module that `sac2c` finds itself" in
/// `doc/design/versions-and-lock-file.md`). The error is
/// [`ResolutionError::FoundBySac2c`], for the module of the package nearest
/// to the project, and of those the lowest name.
///
/// This runs when building, not when choosing versions, because it depends
/// on the machine and not on the lock file.
pub fn check_found_modules(
    project: &Package,
    lock: &LockFile,
    packages: &BTreeMap<PackageName, BuildPackage>,
    found: &FoundModules,
) -> Result<(), ResolutionError> {
    let chain = chains(project, lock);
    let mut names: Vec<&PackageName> = packages.keys().collect();
    names.sort_by_key(|name| (chain(name).len(), *name));
    for name in names {
        for (module, file) in &packages[name].modules {
            let Some(found_module) = found.find(module) else {
                continue;
            };
            let left = format!("{}, {file}", describe(lock, name));
            let right = format!("({})", chain(name).join(" → "));
            let loads = match found_module {
                FoundModule::Tree(tree) => format!("sac2c would load {}", tree.path.display()),
                FoundModule::Own(own) => {
                    format!("sac2c loads its own module {own} for every program")
                }
            };
            let advice = if *name == project.name {
                "Rename the module.".to_string()
            } else {
                format!("Ask the maintainer of {name} to rename the module.")
            };
            return Err(ResolutionError::FoundBySac2c {
                module: module.clone(),
                package: name.clone(),
                details: vec![format!("{left}        {right}"), loads, advice],
            });
        }
    }
    Ok(())
}

/// A package whose `KnapSaC.toml` is read, and where its source code is.
struct Read {
    package: Package,
    source: Source,
}

/// Where the source code of a package is.
enum Source {
    /// In a directory on disk: the project or a path dependency.
    Dir(PathBuf),
    /// In a version of a Git repository, which is downloaded only when its
    /// modules are needed.
    Git(Box<GitPackage>),
}

/// Reads the `KnapSaC.toml` of the package `name` in `lock`.
fn read_package(
    project_dir: &Path,
    project: &Package,
    lock: &LockFile,
    name: &PackageName,
    git: &Git,
    cache: &Cache,
    output: &Output,
) -> Result<Read, ResolutionError> {
    let path = match &lock.packages[name].kind {
        PackageKind::Project => {
            return Ok(Read {
                package: project.clone(),
                source: Source::Dir(project_dir.to_path_buf()),
            });
        }
        PackageKind::RelativePath(path) | PackageKind::AbsolutePath(path) => path,
        PackageKind::Repository(repository) => {
            let revision = match &repository.reference {
                Reference::Version { tag, .. } => Revision::Tag {
                    tag: tag.clone(),
                    commit: repository.commit.clone(),
                },
                Reference::Branch(_) | Reference::Rev => {
                    Revision::Commit(repository.commit.clone())
                }
            };
            let url = &repository.git;
            return match cache.git_package(git, url, &revision, name, output)? {
                Lookup::Found(package) => Ok(Read {
                    package: package.package.clone(),
                    source: Source::Git(package),
                }),
                Lookup::NotInVersion(reason) => Err(ResolutionError::NotInCommit {
                    name: name.clone(),
                    url: url.to_string(),
                    commit: repository.commit.clone(),
                    reason: Box::new(reason),
                }),
            };
        }
    };
    // A relative path is relative to the project's directory; an absolute
    // one replaces it.
    let package = path_package(project_dir, name, Path::new(path))
        .map_err(|error| ResolutionError::Dependency(Box::new(error)))?;
    Ok(Read {
        package: package.package,
        source: Source::Dir(package.dir),
    })
}

/// Fails if two packages in `packages` contain a module with the same name,
/// compared without case. Of several, the module with the lowest name is
/// reported.
fn check_clashes(
    lock: &LockFile,
    packages: &BTreeMap<PackageName, BuildPackage>,
    chain: &impl Fn(&PackageName) -> Vec<String>,
) -> Result<(), ResolutionError> {
    let mut by_name: BTreeMap<String, Vec<(&PackageName, &ModuleName, &PackagePath)>> =
        BTreeMap::new();
    for (name, package) in packages {
        for (module, file) in &package.modules {
            by_name
                .entry(module.folded())
                .or_default()
                .push((name, module, file));
        }
    }
    let Some(mut clash) = by_name.into_values().find(|found| found.len() > 1) else {
        return Ok(());
    };
    // The package nearest to the project first, as in the design's example.
    clash.sort_by_key(|(name, _, _)| (chain(name).len(), *name));
    let module = clash[0].1.clone();
    let mut also: Vec<ModuleName> = Vec::new();
    for (_, other, _) in &clash {
        if **other != module && !also.contains(other) {
            also.push((*other).clone());
        }
    }

    let lines: Vec<(String, String)> = clash
        .iter()
        .map(|(name, _, file)| {
            (
                format!("{}, {file}", describe(lock, name)),
                format!("({})", chain(name).join(" → ")),
            )
        })
        .collect();
    let width = lines.iter().map(|(left, _)| left.chars().count()).max();
    let width = width.unwrap_or_default() + 4;
    let mut details: Vec<String> = lines
        .into_iter()
        .map(|(left, right)| format!("{left:width$}{right}"))
        .collect();

    details.push(format!(
        "A build can use only one module called {module}. You can:"
    ));
    let mut tops: Vec<String> = Vec::new();
    for (name, _, _) in &clash {
        if let Some(top) = chain(name).get(1)
            && !tops.contains(top)
        {
            tops.push(top.clone());
        }
    }
    if !tops.is_empty() {
        let project = chain(clash[0].0)[0].clone();
        details.push(format!(
            "- remove or replace a dependency at the top of a chain: {} in {project};",
            or_list(&tops)
        ));
    }
    let has_versions = clash
        .iter()
        .any(|(name, _, _)| version(lock, name).is_some());
    if has_versions {
        details.push(
            "- require another version with \"=\", if one is known not to have this module;"
                .to_string(),
        );
    }
    details.push("- ask a maintainer to rename the module.".to_string());
    Err(ResolutionError::ModuleClash {
        module,
        also,
        packages: clash.len(),
        details,
    })
}

/// The heading of [`ResolutionError::ModuleClash`], such as `module Fft
/// (also FFT) is in two packages`.
pub(super) fn clash_heading(module: &ModuleName, also: &[ModuleName], packages: usize) -> String {
    let also = if also.is_empty() {
        String::new()
    } else {
        let names: Vec<String> = also.iter().map(ModuleName::to_string).collect();
        format!(" (also {})", names.join(", "))
    };
    let count = match packages {
        2 => "two".to_string(),
        n => n.to_string(),
    };
    format!("module {module}{also} is in {count} packages")
}

/// The locked version of the package `name`, if it has one.
fn version(lock: &LockFile, name: &PackageName) -> Option<String> {
    match &lock.packages.get(name)?.kind {
        PackageKind::Repository(repository) => match &repository.reference {
            Reference::Version { version, .. } => Some(version.to_string()),
            Reference::Branch(_) | Reference::Rev => None,
        },
        PackageKind::Project | PackageKind::RelativePath(_) | PackageKind::AbsolutePath(_) => None,
    }
}

/// A package with its version, such as `fft 0.3.2`, or only its name if it
/// has no version.
pub(super) fn describe(lock: &LockFile, name: &PackageName) -> String {
    match version(lock, name) {
        Some(version) => format!("{name} {version}"),
        None => name.to_string(),
    }
}

/// `items` as a choice, such as `a`, `a or b` or `a, b or c`.
fn or_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}
