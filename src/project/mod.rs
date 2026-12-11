//! The project that a command works on: [finding it](find_project) (see
//! "Finding the project" in `doc/design/command-line-interface.md`),
//! [reading it](read_project), its [project lock](ProjectLock), its path
//! dependencies ([`dependency`]), and
//! finding the modules of its packages ([`library`]).

pub mod dependency;
#[cfg(test)]
mod dependency_test;
pub mod library;
#[cfg(test)]
mod library_test;
#[cfg(test)]
mod project_test;

use std::fs::TryLockError;
use std::io;
use std::path::{Path, PathBuf};

use crate::file_access::{self, FileAccessError, HeldLock};
use crate::manifest::configuration::{Configuration, ConfigurationError, FILE_NAME, Package};
use crate::output::Output;

/// An error of finding the project.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    /// No `KnapSaC.toml` in the current directory or its parents.
    #[error("could not find `KnapSaC.toml` in `{}` or any parent directory", dir.display())]
    NotFound {
        /// The directory where the search started.
        dir: PathBuf,
    },
    /// The project lock cannot be locked.
    #[error("cannot lock `{}`", path.display())]
    Lock {
        /// The lock file, `target/build.lock`.
        path: PathBuf,
        /// The error of the lock.
        #[source]
        source: io::Error,
    },
    /// The project's `KnapSaC.toml` has no `[package]`, only `[packages]`
    /// (see "`[packages]`" in `doc/design/configuration-file.md`).
    #[error("`{}` has no [package], so it describes no package to build", file.display())]
    NoPackage {
        /// The project's `KnapSaC.toml`.
        file: PathBuf,
        /// The line that names the packages in `[packages]`, if it has any.
        details: Vec<String>,
    },
    /// The project's `KnapSaC.toml` cannot be read, or is not valid.
    #[error(transparent)]
    Configuration(#[from] ConfigurationError),
    /// A file cannot be checked.
    #[error(transparent)]
    FileAccess(#[from] FileAccessError),
}

impl ProjectError {
    /// The lines that the program prints below the `error:` line: for a
    /// missing project, the suggestion to make one, and for a project with
    /// only `[packages]`, the packages in it.
    pub fn details(&self) -> Vec<&str> {
        match self {
            ProjectError::NotFound { .. } => {
                vec!["To make this directory into a new project, run `knapsac init`."]
            }
            ProjectError::NoPackage { details, .. } => details.iter().map(String::as_str).collect(),
            ProjectError::Lock { .. }
            | ProjectError::Configuration(_)
            | ProjectError::FileAccess(_) => Vec::new(),
        }
    }
}

/// The project lock, `target/build.lock` (see "The project lock" in
/// `doc/design/building-and-running.md`), held until it is dropped.
///
/// A command takes it before it reads `KnapSaC.lock`, and before it opens
/// the central cache, so that two commands in one project never both choose
/// versions and write the lock file.
#[derive(Debug)]
pub struct ProjectLock {
    project_dir: PathBuf,
    _lock: HeldLock,
}

impl ProjectLock {
    /// Takes the project lock of the project in `project_dir`. A project
    /// without `target/` gets one, with only `build.lock`. While another
    /// process holds the lock, this prints once `Waiting for another KnapSaC
    /// process that uses this project`, and waits without a time limit.
    ///
    /// ```
    /// use knapsac::project::ProjectLock;
    /// use knapsac::testing::{TestDir, no_output};
    ///
    /// let dir = TestDir::new();
    /// let lock = ProjectLock::take(dir.path(), &no_output()).unwrap();
    /// assert!(dir.path().join("target/build.lock").is_file());
    /// assert_eq!(lock.project_dir(), dir.path());
    /// ```
    pub fn take(project_dir: &Path, output: &Output) -> Result<ProjectLock, ProjectError> {
        let target = project_dir.join("target");
        file_access::create_dir_all(&target)?;
        let path = target.join("build.lock");
        let file = file_access::open_lock_file(&path)?;
        let lock_error = |source| ProjectError::Lock {
            path: path.clone(),
            source,
        };
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                output.status(
                    "Waiting",
                    "for another KnapSaC process that uses this project",
                );
                file.lock().map_err(lock_error)?;
            }
            Err(TryLockError::Error(source)) => return Err(lock_error(source)),
        }
        Ok(ProjectLock {
            project_dir: project_dir.to_path_buf(),
            _lock: HeldLock::new(file),
        })
    }

    /// The project's directory.
    pub fn project_dir(&self) -> &Path {
        &self.project_dir
    }
}

/// Finds the project for `current_dir`, an absolute path: the nearest
/// directory with a `KnapSaC.toml`, looking first in `current_dir` and then in
/// each parent.
///
/// Without the feature `real-directories`, the search stops at the test
/// directory, and `current_dir` must be inside one.
///
/// ```
/// use knapsac::project::find_project;
/// use knapsac::testing::TestDir;
///
/// let dir = TestDir::new();
/// dir.file("KnapSaC.toml", "");
/// let src = dir.dir("src");
/// assert_eq!(find_project(&src).unwrap(), dir.path());
/// ```
pub fn find_project(current_dir: &Path) -> Result<PathBuf, ProjectError> {
    for (index, dir) in current_dir.ancestors().enumerate() {
        match file_access::exists(&dir.join(FILE_NAME)) {
            Ok(true) => return Ok(dir.to_path_buf()),
            Ok(false) => {}
            // A parent outside the test directories ends the search.
            Err(FileAccessError::Outside { .. }) if index > 0 => break,
            Err(error) => return Err(error.into()),
        }
    }
    Err(ProjectError::NotFound {
        dir: current_dir.to_path_buf(),
    })
}

/// Reads the `[package]` of the project in `project_dir` from its
/// `KnapSaC.toml`. A file with only `[packages]` describes no package, and
/// is [`ProjectError::NoPackage`], which names the packages in
/// `[packages]`, sorted by name, such as `It lists the packages blas and
/// fft2d. Run KnapSaC in the directory of one of them.`
///
/// ```
/// use knapsac::project::read_project;
/// use knapsac::testing::TestDir;
///
/// let dir = TestDir::new();
/// dir.file("KnapSaC.toml", "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src\"\n");
/// assert_eq!(read_project(dir.path()).unwrap().name.as_str(), "matrix");
/// ```
pub fn read_project(project_dir: &Path) -> Result<Package, ProjectError> {
    let file = project_dir.join(FILE_NAME);
    let configuration = Configuration::read(&file)?;
    if let Some(package) = configuration.package {
        return Ok(package);
    }
    let names: Vec<String> = configuration
        .packages
        .keys()
        .map(|name| name.to_string())
        .collect();
    let details = match names.as_slice() {
        [] => Vec::new(),
        [one] => vec![format!(
            "It lists the package {one}. Run KnapSaC in its directory."
        )],
        [rest @ .., last] => vec![format!(
            "It lists the packages {} and {last}. Run KnapSaC in the directory of one of them.",
            rest.join(", ")
        )],
    };
    Err(ProjectError::NoPackage { file, details })
}
