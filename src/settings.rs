//! The settings file of the user, not of a project, such as the default for
//! `--jobs` and `-t` (see "The settings file" in
//! `doc/design/building-and-running.md`).
//!
//! The library takes the settings from its caller. Only the program finds the
//! file, with [`location`] and [`default_location`], and reads it with
//! [`Settings::read`].

use std::ffi::OsStr;
use std::io;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use toml_edit::{Document, Key};

use crate::file_access::{self, FileAccessError};
use crate::manifest::toml_reading::{describe, line};
use crate::sac2c::{Sac2cError, Target};

/// The settings, from the settings file, or the defaults without one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// `jobs`, the default for `--jobs`, if the file gives it. Without it, the
    /// default is 1.
    pub jobs: Option<NonZeroUsize>,
    /// `target`, the default for `-t`, if the file gives it. Without it, the
    /// target is `default_sbi`.
    pub target: Option<Target>,
}

/// An error of reading the settings file.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// `KNAPSAC_SETTINGS` is not an absolute path.
    #[error("KNAPSAC_SETTINGS is `{}`, which is not an absolute path", path.display())]
    NotAbsolute {
        /// The value of `KNAPSAC_SETTINGS`.
        path: PathBuf,
    },
    /// The file cannot be read.
    #[error(transparent)]
    FileAccess(#[from] FileAccessError),
    /// The file is not valid TOML.
    #[error("`{}`, line {line}: this is not valid TOML: {message}", path.display())]
    Syntax {
        /// The file.
        path: PathBuf,
        /// The line of the error, from 1.
        line: usize,
        /// What the TOML parser says.
        message: String,
    },
    /// A field breaks a rule.
    #[error("`{}`, line {line}: invalid `{field}`", path.display())]
    Invalid {
        /// The file.
        path: PathBuf,
        /// The line of the field, from 1.
        line: usize,
        /// The field, such as `jobs`.
        field: String,
        /// The rule that it breaks.
        #[source]
        problem: SettingsProblem,
    },
}

/// The rule that a field of the settings file breaks.
#[derive(Debug, thiserror::Error)]
pub enum SettingsProblem {
    /// A field that the settings file does not have.
    #[error("it is not a field of the settings file")]
    Unknown,
    /// A value has the wrong type.
    #[error("it must be {expected}, not {found}")]
    WrongType {
        /// What it must be, such as `a string`.
        expected: &'static str,
        /// What it is, such as `an integer`.
        found: &'static str,
    },
    /// A number that must be greater than 0 is not.
    #[error("it must be a whole number greater than 0, not {0}")]
    NotPositive(i64),
    /// A target whose name breaks the rules, [`Sac2cError::InvalidTarget`].
    /// It is boxed, so that [`crate::Error`] stays small.
    #[error(transparent)]
    Target(Box<Sac2cError>),
}

/// The fields of the settings file. Phase 16 adds the timeouts of the
/// package index.
const FIELDS: &[&str] = &["jobs", "target"];

impl Settings {
    /// The number of calls of `sac2c` that may run at once: `given`, from
    /// `--jobs`, else `jobs` of the settings file, else 1.
    ///
    /// ```
    /// use std::num::NonZeroUsize;
    /// use knapsac::settings::Settings;
    ///
    /// let settings = Settings { jobs: NonZeroUsize::new(4), target: None };
    /// assert_eq!(settings.jobs(None).get(), 4);
    /// assert_eq!(settings.jobs(NonZeroUsize::new(2)).get(), 2);
    /// assert_eq!(Settings::default().jobs(None).get(), 1);
    /// ```
    pub fn jobs(&self, given: Option<NonZeroUsize>) -> NonZeroUsize {
        given.or(self.jobs).unwrap_or(NonZeroUsize::MIN)
    }

    /// Reads and checks the settings file at `path`. A missing file means
    /// the defaults.
    ///
    /// ```
    /// use knapsac::settings::Settings;
    /// use knapsac::testing::TestDir;
    ///
    /// let dir = TestDir::new();
    /// assert_eq!(Settings::read(&dir.join("settings.toml")).unwrap(), Settings::default());
    /// let path = dir.file("settings.toml", "jobs = 2\ntarget = \"mt_pth\"\n");
    /// let settings = Settings::read(&path).unwrap();
    /// assert_eq!(settings.jobs.unwrap().get(), 2);
    /// assert_eq!(settings.target.unwrap().as_str(), "mt_pth");
    /// ```
    pub fn read(path: &Path) -> Result<Self, SettingsError> {
        let text = match file_access::read_to_string(path) {
            Ok(text) => text,
            Err(FileAccessError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
                return Ok(Settings::default());
            }
            Err(error) => return Err(error.into()),
        };
        Self::parse(&text, path)
    }

    /// Checks the text of a settings file. `path` is only used in errors.
    pub fn parse(text: &str, path: &Path) -> Result<Self, SettingsError> {
        let document = Document::parse(text).map_err(|error| SettingsError::Syntax {
            path: path.to_path_buf(),
            line: line(text, error.span(), 1),
            message: error.message().to_string(),
        })?;
        let table = document.as_table();
        let mut settings = Settings::default();
        for (key, item) in table.iter() {
            let invalid = |problem| SettingsError::Invalid {
                path: path.to_path_buf(),
                line: line(text, table.key(key).and_then(Key::span), 1),
                field: key.to_string(),
                problem,
            };
            let wrong_type = |expected| {
                invalid(SettingsProblem::WrongType {
                    expected,
                    found: describe(item),
                })
            };
            if !FIELDS.contains(&key) {
                return Err(invalid(SettingsProblem::Unknown));
            }
            match key {
                "jobs" => {
                    let number = item.as_integer().ok_or_else(|| wrong_type("an integer"))?;
                    let jobs = usize::try_from(number)
                        .ok()
                        .and_then(NonZeroUsize::new)
                        .ok_or_else(|| invalid(SettingsProblem::NotPositive(number)))?;
                    settings.jobs = Some(jobs);
                }
                _ => {
                    let name = item.as_str().ok_or_else(|| wrong_type("a string"))?;
                    let target = Target::new(name)
                        .map_err(|error| invalid(SettingsProblem::Target(Box::new(error))))?;
                    settings.target = Some(target);
                }
            }
        }
        Ok(settings)
    }
}

/// Where the settings file is: `KNAPSAC_SETTINGS`, which must be an
/// absolute path, else `default`. Without either, there is no file, which
/// means the defaults.
///
/// ```
/// use std::ffi::OsStr;
/// use std::path::PathBuf;
/// use knapsac::settings::location;
///
/// let default = Some(PathBuf::from("/home/me/.config/knapsac/settings.toml"));
/// assert_eq!(location(None, default.clone()).unwrap(), default);
/// let given = location(Some(OsStr::new("/elsewhere.toml")), default).unwrap();
/// assert_eq!(given, Some(PathBuf::from("/elsewhere.toml")));
/// assert!(location(Some(OsStr::new("settings.toml")), None).is_err());
/// ```
pub fn location(
    knapsac_settings: Option<&OsStr>,
    default: Option<PathBuf>,
) -> Result<Option<PathBuf>, SettingsError> {
    match knapsac_settings {
        Some(value) => {
            let path = PathBuf::from(value);
            if path.is_absolute() {
                Ok(Some(path))
            } else {
                Err(SettingsError::NotAbsolute { path })
            }
        }
        None => Ok(default),
    }
}

/// The default location of the settings file for real use: on Linux
/// `$XDG_CONFIG_HOME/knapsac/settings.toml`, or
/// `~/.config/knapsac/settings.toml` if `XDG_CONFIG_HOME` is not set or not
/// absolute; on macOS `~/Library/Application Support/knapsac/settings.toml`.
/// Without the home directory, there is none.
///
/// ```
/// use std::ffi::OsStr;
/// use std::path::{Path, PathBuf};
/// use knapsac::settings::default_location;
///
/// if cfg!(target_os = "linux") {
///     let home = Some(Path::new("/home/me"));
///     assert_eq!(
///         default_location(Some(OsStr::new("/xdg")), home),
///         Some(PathBuf::from("/xdg/knapsac/settings.toml"))
///     );
///     assert_eq!(
///         default_location(Some(OsStr::new("xdg")), home),
///         Some(PathBuf::from("/home/me/.config/knapsac/settings.toml"))
///     );
/// }
/// ```
pub fn default_location(xdg_config_home: Option<&OsStr>, home: Option<&Path>) -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return home.map(|home| home.join("Library/Application Support/knapsac/settings.toml"));
    }
    match xdg_config_home.map(Path::new) {
        Some(dir) if dir.is_absolute() => Some(dir.join("knapsac/settings.toml")),
        _ => home.map(|home| home.join(".config/knapsac/settings.toml")),
    }
}
