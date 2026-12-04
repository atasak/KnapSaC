//! What the program's commands get from the global options, the settings
//! and the environment: the [`Context`] of every command, and what
//! `knapsac build`, `run` and `debug` need for their request
//! ([`Building`]).

use std::ffi::OsString;
use std::io::IsTerminal;
use std::path::PathBuf;

use knapsac::commands::build::BuildRequest;
use knapsac::index::PackageIndex;
use knapsac::index::https::HttpsClient;
use knapsac::output::{ColorChoice, Output, Verbosity};
use knapsac::sac2c::command_line::GivenOption;
use knapsac::sac2c::{Sac2c, Target};
use knapsac::settings::Settings;

#[cfg(not(feature = "real-directories"))]
use super::TEST_DIR;
use super::{BuildOptions, Color, GlobalOptions};

/// What every command gets from the global options and the environment.
pub(crate) struct Context {
    /// Where messages go.
    pub(crate) output: Output,
    /// `--sac2c`.
    sac2c: Option<OsString>,
}

impl Context {
    /// The context from the global options.
    pub(crate) fn new(options: GlobalOptions) -> Self {
        let verbosity = match (options.quiet, options.verbose) {
            (true, _) => Verbosity::Quiet,
            (false, true) => Verbosity::Verbose,
            (false, false) => Verbosity::Normal,
        };
        let color = match options.color {
            Color::Auto => ColorChoice::Auto,
            Color::Always => ColorChoice::Always,
            Color::Never => ColorChoice::Never,
        };
        let color = color.colors(
            std::io::stderr().is_terminal(),
            std::env::var_os("NO_COLOR").is_some(),
        );
        Context {
            output: Output::new(verbosity, color),
            sac2c: options.sac2c,
        }
    }

    /// The directory that the program runs in.
    pub(crate) fn current_dir() -> Result<PathBuf, knapsac::Error> {
        std::env::current_dir().map_err(|source| {
            knapsac::file_access::FileAccessError::Io {
                operation: "find the current directory",
                path: PathBuf::from("."),
                source,
            }
            .into()
        })
    }

    /// The project that a command works on.
    pub(crate) fn project() -> Result<PathBuf, knapsac::Error> {
        Ok(knapsac::project::find_project(&Self::current_dir()?)?)
    }

    /// The location of the central cache: `KNAPSAC_HOME`, or the default.
    /// Without the feature `real-directories`, the default is `cache` in the
    /// test directory.
    pub(crate) fn cache() -> Result<PathBuf, knapsac::Error> {
        #[cfg(not(feature = "real-directories"))]
        let default = TEST_DIR.get().map(|dir| dir.join("cache"));
        #[cfg(feature = "real-directories")]
        let default = knapsac::cache::default_location(
            std::env::var_os("XDG_CACHE_HOME").as_deref(),
            std::env::home_dir().as_deref(),
        );
        Ok(knapsac::cache::location(
            std::env::var_os("KNAPSAC_HOME").as_deref(),
            default,
        )?)
    }

    /// The settings, from the file of `KNAPSAC_SETTINGS`, or else the
    /// default file, or the defaults if there is no file. Without the
    /// feature `real-directories`, the default file is `settings.toml` in
    /// the test directory.
    pub(crate) fn settings() -> Result<Settings, knapsac::Error> {
        #[cfg(not(feature = "real-directories"))]
        let default = TEST_DIR.get().map(|dir| dir.join("settings.toml"));
        #[cfg(feature = "real-directories")]
        let default = knapsac::settings::default_location(
            std::env::var_os("XDG_CONFIG_HOME").as_deref(),
            std::env::home_dir().as_deref(),
        );
        let location =
            knapsac::settings::location(std::env::var_os("KNAPSAC_SETTINGS").as_deref(), default)?;
        match location {
            Some(path) => Ok(Settings::read(&path)?),
            None => Ok(Settings::default()),
        }
    }

    /// The package index: at `KNAPSAC_INDEX`, or the default, downloaded with
    /// the timeouts of `settings`. An error of its location is only reported
    /// when the command needs the index.
    pub(crate) fn index(settings: &Settings) -> PackageIndex {
        let location = knapsac::index::location(std::env::var_os("KNAPSAC_INDEX").as_deref());
        let client = HttpsClient::new(settings.index_connect_timeout(), settings.index_timeout());
        PackageIndex::new(location, Box::new(client))
    }

    /// The `sac2c` to use, only for a command that calls it, with
    /// `SAC_TREE_PATH`.
    pub(crate) fn sac2c(&self) -> Result<Sac2c, knapsac::Error> {
        let variable = std::env::var_os("KNAPSAC_SAC2C");
        let search_path = std::env::var_os("PATH").unwrap_or_default();
        let path = knapsac::sac2c::find_sac2c(
            self.sac2c.as_deref(),
            variable.as_deref(),
            &search_path,
            &Self::current_dir()?,
        )?;
        Ok(Sac2c::new(path, std::env::var_os("SAC_TREE_PATH")))
    }
}

/// What `knapsac build`, `run` and `debug` get from the settings and the
/// environment, for their [`BuildRequest`], with the package index.
pub(crate) struct Building {
    project_dir: PathBuf,
    cache_root: PathBuf,
    index: PackageIndex,
    sac2c: Sac2c,
    targets: Vec<Target>,
    jobs: std::num::NonZeroUsize,
}

impl Building {
    /// Reads the settings, chooses the targets from those of the command
    /// line, `targets`, and finds the project, `sac2c` and the cache.
    pub(crate) fn new(
        targets: Vec<Target>,
        options: &BuildOptions,
        context: &Context,
    ) -> Result<Self, knapsac::Error> {
        let settings = Context::settings()?;
        let targets =
            knapsac::sac2c::command_line::choose_targets(targets, settings.target.as_ref());
        Ok(Building {
            project_dir: Context::project()?,
            sac2c: context.sac2c()?,
            cache_root: Context::cache()?,
            index: Context::index(&settings),
            targets,
            jobs: settings.jobs(options.jobs),
        })
    }

    /// The request, with KnapSaC's own `options`, the options of `sac2c` on
    /// the command line, `sac2c_options`, and `--debug`.
    pub(crate) fn request<'a>(
        &'a self,
        options: &'a BuildOptions,
        sac2c_options: &'a [GivenOption],
        debug: bool,
    ) -> BuildRequest<'a> {
        BuildRequest {
            project_dir: &self.project_dir,
            cache_root: &self.cache_root,
            index: &self.index,
            sac2c: &self.sac2c,
            targets: &self.targets,
            profile: options.profile.as_ref(),
            options: sac2c_options,
            debug,
            jobs: self.jobs,
            locked: options.locked,
        }
    }
}
