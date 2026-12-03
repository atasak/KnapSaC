//! The project that a command works on: [finding it](find_project) (see
//! "Finding the project" in `doc/design/command-line-interface.md`).

use std::path::{Path, PathBuf};

use crate::file_access::{self, FileAccessError};

/// The name of the configuration file, which marks a project's directory.
const CONFIGURATION_FILE: &str = "KnapSaC.toml";

/// An error of finding the project.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    /// No `KnapSaC.toml` in the current directory or its parents.
    #[error("could not find `KnapSaC.toml` in `{}` or any parent directory", dir.display())]
    NotFound {
        /// The directory where the search started.
        dir: PathBuf,
    },
    /// A file cannot be checked.
    #[error(transparent)]
    FileAccess(#[from] FileAccessError),
}

impl ProjectError {
    /// The lines that the program prints below the `error:` line: for a
    /// missing project, the suggestion to make one.
    pub fn details(&self) -> Vec<&str> {
        match self {
            ProjectError::NotFound { .. } => {
                vec!["To make this directory into a new project, run `knapsac init`."]
            }
            ProjectError::FileAccess(error) => error.details(),
        }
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
        match file_access::exists(&dir.join(CONFIGURATION_FILE)) {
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
