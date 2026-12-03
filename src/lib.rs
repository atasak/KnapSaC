//! KnapSaC, a package manager and build system for Single Assignment C (SaC).
//!
//! This library contains everything that KnapSaC does. The program `knapsac`
//! only reads the command line and the environment, calls the library, and
//! prints the results and errors.
//!
//! Every operation on files goes through [`file_access`]. Without the feature
//! `real-directories`, it only allows files in test directories, and the
//! module [`testing`] helps tests to make them.

pub mod file_access;
#[cfg(test)]
mod file_access_test;
#[cfg(test)]
mod proptest_config;
#[cfg(test)]
mod proptest_config_test;
mod real_directories_guard;
#[cfg(not(feature = "real-directories"))]
pub mod testing;
#[cfg(test)]
mod testing_test;

/// An error of the library. Each area has its own error type, which a variant
/// contains.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// An error of [restricted file access](file_access), or of an operation
    /// on files or `git`.
    #[error(transparent)]
    FileAccess(#[from] file_access::FileAccessError),
}

impl Error {
    /// The lines that the program prints below the `error:` line, before the
    /// causes, such as the output of a failed command.
    pub fn details(&self) -> Vec<&str> {
        match self {
            Error::FileAccess(error) => error.details(),
        }
    }
}
