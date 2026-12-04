//! KnapSaC, a package manager and build system for Single Assignment C (SaC).
//!
//! This library contains everything that KnapSaC does. The program `knapsac`
//! only reads the command line and the environment, calls the library, and
//! prints the results and errors.
//!
//! Messages go through [`output`]. Every operation on files goes through [`file_access`]. Without the feature
//! `real-directories`, it only allows files in test directories, and the
//! module [`testing`] helps tests to make them.
//!
//! The modules are layers, and each uses only the layers before it:
//! [`output`], [`file_access`], [`manifest`], [`git`], [`project`], the
//! areas, and [`commands`]. The areas are in this order too: [`sac2c`] and
//! [`cache`], which do not use each other; then [`index`], the package
//! index, which uses the cache; then [`resolution`], which uses these; then
//! [`build`], which uses all of them. After the areas comes
//! [`settings`], the settings file of the user.

// The functions of `build.rs`, which make the table of `sac2c`'s options, so
// that their tests run with the library's. `build.rs` uses all of them.
pub mod build;
#[cfg(test)]
#[allow(dead_code)]
#[path = "../build/table.rs"]
mod build_table;
pub mod cache;
pub mod commands;
pub mod file_access;
pub mod git;
#[cfg(test)]
mod git_test;
pub mod index;
pub mod manifest;
pub mod output;
#[cfg(test)]
mod output_test;
pub mod project;
pub mod resolution;
pub mod sac2c;
pub mod settings;
#[cfg(test)]
mod settings_test;
#[cfg(not(feature = "real-directories"))]
pub mod testing;

/// An error of the library. Each area has its own error type, which a variant
/// contains.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// An error of building.
    #[error(transparent)]
    Build(#[from] build::BuildError),
    /// An error of the central cache.
    #[error(transparent)]
    Cache(#[from] cache::CacheError),
    /// An error of reading `KnapSaC.toml`.
    #[error(transparent)]
    Configuration(#[from] manifest::configuration::ConfigurationError),
    /// An error of `knapsac debug`.
    #[error(transparent)]
    Debug(#[from] commands::debug::DebugError),
    /// An error of a path dependency.
    #[error(transparent)]
    Dependency(#[from] project::dependency::DependencyError),
    /// An error of [restricted file access](file_access), or of an operation
    /// on files.
    #[error(transparent)]
    FileAccess(#[from] file_access::FileAccessError),
    /// An error of running `git`.
    #[error(transparent)]
    Git(#[from] git::GitError),
    /// An error of the package index.
    #[error(transparent)]
    Index(#[from] index::IndexError),
    /// An error of `knapsac init`.
    #[error(transparent)]
    Init(#[from] commands::init::InitError),
    /// An error of finding a package's modules.
    #[error(transparent)]
    Library(#[from] project::library::LibraryError),
    /// An error of reading or writing `KnapSaC.lock`.
    #[error(transparent)]
    LockFile(#[from] manifest::lock_file::LockFileError),
    /// An error of the options of `sac2c`, on the command line or in a
    /// profile.
    #[error(transparent)]
    Options(#[from] sac2c::command_line::OptionError),
    /// An error of finding the project.
    #[error(transparent)]
    Project(#[from] project::ProjectError),
    /// An error of version resolution.
    #[error(transparent)]
    Resolution(#[from] resolution::ResolutionError),
    /// An error of `knapsac run`.
    #[error(transparent)]
    Run(#[from] commands::run::RunError),
    /// An error of finding or running `sac2c`.
    #[error(transparent)]
    Sac2c(#[from] sac2c::Sac2cError),
    /// An error of reading the settings file.
    #[error(transparent)]
    Settings(#[from] settings::SettingsError),
}

impl Error {
    /// The lines that the program prints below the `error:` line, before the
    /// causes, such as the output of a failed command.
    pub fn details(&self) -> Vec<String> {
        let lines = match self {
            Error::Build(error) => error.details(),
            Error::Cache(error) => error.details(),
            Error::Configuration(_)
            | Error::Dependency(_)
            | Error::FileAccess(_)
            | Error::Index(_)
            | Error::Library(_)
            | Error::Settings(_) => Vec::new(),
            Error::Git(error) => error.details(),
            Error::Init(error) => error.details(),
            Error::LockFile(error) => error.details(),
            Error::Options(error) => return error.details(),
            Error::Project(error) => error.details(),
            Error::Resolution(error) => error.details(),
            Error::Run(error) => error.details(),
            Error::Debug(error) => error.details(),
            Error::Sac2c(error) => error.details(),
        };
        lines.into_iter().map(String::from).collect()
    }
}
