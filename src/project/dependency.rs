//! Path dependencies (see "`[dependencies]`" in
//! `doc/design/configuration-file.md`): a package on this machine, which is
//! used where it is, with no version.

use std::path::{Path, PathBuf};

use crate::file_access::{self, FileAccessError};
use crate::manifest::configuration::{Configuration, ConfigurationError, FILE_NAME, Package};
use crate::manifest::identifiers::PackageName;

/// An error of a path dependency.
#[derive(Debug, thiserror::Error)]
pub enum DependencyError {
    /// The directory of a path dependency has no `KnapSaC.toml`.
    #[error(
        "the path dependency {name} of `{}` is `{}`, which has no {FILE_NAME}",
        declared_in.display(), dir.display()
    )]
    NoFile {
        /// The dependency's name.
        name: PackageName,
        /// The directory of the `KnapSaC.toml` that declares it.
        declared_in: PathBuf,
        /// The dependency's directory.
        dir: PathBuf,
    },
    /// The `KnapSaC.toml` of a path dependency is not that of the package
    /// that the dependency names.
    #[error(
        "the path dependency {name} of `{}` is `{}`, whose {FILE_NAME} {}",
        declared_in.display(),
        dir.display(),
        match found {
            Some(found) => format!("is that of {found}"),
            None => "has no [package]".to_string(),
        }
    )]
    OtherName {
        /// The dependency's name.
        name: PackageName,
        /// The directory of the `KnapSaC.toml` that declares it.
        declared_in: PathBuf,
        /// The dependency's directory.
        dir: PathBuf,
        /// The name in its `[package]`, or `None` if it has none.
        found: Option<PackageName>,
    },
    /// The `KnapSaC.toml` of a path dependency cannot be read, or is not
    /// valid.
    #[error(transparent)]
    Configuration(#[from] ConfigurationError),
    /// A file cannot be checked.
    #[error(transparent)]
    FileAccess(#[from] FileAccessError),
}

/// A package from a path dependency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathPackage {
    /// The package's directory: the path of the dependency, which is
    /// relative to `declared_in` for `relative-path`.
    pub dir: PathBuf,
    /// The package, from its `KnapSaC.toml`.
    pub package: Package,
}

/// Reads the package of the path dependency `name` with the path `path`, of
/// `relative-path` or `absolute-path`, which the `KnapSaC.toml` in the
/// directory `declared_in` declares.
///
/// The package is used where it is. Its directory must have a
/// `KnapSaC.toml`, whose `[package]` is called `name`. Unlike a package from
/// Git, it may have path dependencies and dependencies on a branch or a
/// commit, whose relative paths are relative to its own directory.
///
/// ```
/// use std::path::Path;
/// use knapsac::manifest::identifiers::PackageName;
/// use knapsac::project::dependency::path_package;
/// use knapsac::testing::TestDir;
///
/// let dir = TestDir::new();
/// let toml = "[package]\nname = \"utils\"\n\n[library]\ndirs = \"src\"\n";
/// std::fs::write(dir.dir("utils").join("KnapSaC.toml"), toml).unwrap();
/// let project = dir.dir("project");
/// let utils = PackageName::new("utils").unwrap();
/// let package = path_package(&project, &utils, Path::new("../utils")).unwrap();
/// assert_eq!(package.dir, project.join("../utils"));
/// assert_eq!(package.package.name, utils);
/// ```
pub fn path_package(
    declared_in: &Path,
    name: &PackageName,
    path: &Path,
) -> Result<PathPackage, DependencyError> {
    // An absolute `path` replaces `declared_in`.
    let dir = declared_in.join(path);
    let file = dir.join(FILE_NAME);
    if !file_access::exists(&file)? {
        return Err(DependencyError::NoFile {
            name: name.clone(),
            declared_in: declared_in.to_path_buf(),
            dir,
        });
    }
    match Configuration::read(&file)?.package {
        Some(package) if package.name == *name => Ok(PathPackage { dir, package }),
        other => Err(DependencyError::OtherName {
            name: name.clone(),
            declared_in: declared_in.to_path_buf(),
            dir,
            found: other.map(|package| package.name),
        }),
    }
}
