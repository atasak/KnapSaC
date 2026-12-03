//! KnapSaC, a package manager and build system for Single Assignment C (SaC).
//!
//! This library contains everything that KnapSaC does. The program `knapsac`
//! only reads the command line and the environment, calls the library, and
//! prints the results and errors.
//!
//! Messages go through [`output`]. Every operation on files goes through [`file_access`]. Without the feature
//! `real-directories`, it only allows files in test directories, and the
//! module [`testing`] helps tests to make them.

pub mod configuration;
#[cfg(test)]
mod configuration_test;
pub mod file_access;
#[cfg(test)]
mod file_access_test;
pub mod git_url;
#[cfg(test)]
mod git_url_test;
pub mod identifiers;
#[cfg(test)]
mod identifiers_test;
pub mod init;
#[cfg(test)]
mod init_test;
pub mod library;
#[cfg(test)]
mod library_test;
pub mod lock_file;
#[cfg(test)]
mod lock_file_test;
pub mod output;
#[cfg(test)]
mod output_test;
pub mod project;
#[cfg(test)]
mod project_test;
#[cfg(test)]
mod proptest_config;
#[cfg(test)]
mod proptest_config_test;
mod real_directories_guard;
pub mod sac2c;
#[cfg(test)]
mod sac2c_test;
#[cfg(not(feature = "real-directories"))]
pub mod testing;
#[cfg(test)]
mod testing_test;
mod toml_reading;
#[cfg(test)]
mod toml_reading_test;

/// An error of the library. Each area has its own error type, which a variant
/// contains.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// An error of reading `KnapSaC.toml`.
    #[error(transparent)]
    Configuration(#[from] configuration::ConfigurationError),
    /// An error of [restricted file access](file_access), or of an operation
    /// on files or `git`.
    #[error(transparent)]
    FileAccess(#[from] file_access::FileAccessError),
    /// An error of `knapsac init`.
    #[error(transparent)]
    Init(#[from] init::InitError),
    /// An error of finding a package's modules.
    #[error(transparent)]
    Library(#[from] library::LibraryError),
    /// An error of reading or writing `KnapSaC.lock`.
    #[error(transparent)]
    LockFile(#[from] lock_file::LockFileError),
    /// An error of finding the project.
    #[error(transparent)]
    Project(#[from] project::ProjectError),
    /// An error of finding or running `sac2c`.
    #[error(transparent)]
    Sac2c(#[from] sac2c::Sac2cError),
}

impl Error {
    /// The lines that the program prints below the `error:` line, before the
    /// causes, such as the output of a failed command.
    pub fn details(&self) -> Vec<&str> {
        match self {
            Error::Configuration(configuration::ConfigurationError::FileAccess(error))
            | Error::Library(library::LibraryError::FileAccess(error))
            | Error::FileAccess(error) => error.details(),
            Error::Configuration(_) | Error::Library(_) => Vec::new(),
            Error::Init(error) => error.details(),
            Error::LockFile(error) => error.details(),
            Error::Project(error) => error.details(),
            Error::Sac2c(error) => error.details(),
        }
    }
}
