//! The SaC compiler `sac2c`: [finding it](find_sac2c) (see "Finding `sac2c`"
//! in `doc/design/building-and-running.md`).

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::file_access::find_program;

/// Where the `sac2c` to use was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sac2cOrigin {
    /// The global option `--sac2c`.
    Option,
    /// The environment variable `KNAPSAC_SAC2C`.
    Variable,
}

impl Sac2cOrigin {
    fn name(self) -> &'static str {
        match self {
            Sac2cOrigin::Option => "--sac2c",
            Sac2cOrigin::Variable => "KNAPSAC_SAC2C",
        }
    }
}

/// An error of finding or running `sac2c`.
#[derive(Debug, thiserror::Error)]
pub enum Sac2cError {
    /// Neither `--sac2c` nor `KNAPSAC_SAC2C` is given, and `PATH` has no
    /// `sac2c`.
    #[error("sac2c not found in PATH")]
    NotInPath,
    /// The given name is not in `PATH`, or the given path is not a file that
    /// can be run.
    #[error(
        "sac2c not found{}: {} (from {})",
        if is_name(value) { " in PATH" } else { "" },
        value.to_string_lossy(),
        origin.name()
    )]
    NotFound {
        /// The value as it was given.
        value: OsString,
        /// Where it was given.
        origin: Sac2cOrigin,
    },
}

impl Sac2cError {
    /// The lines that the program prints below the `error:` line: how to give
    /// the location of `sac2c`, if none was given.
    pub fn details(&self) -> Vec<&str> {
        match self {
            Sac2cError::NotInPath => {
                vec!["Give its location with --sac2c <path> or KNAPSAC_SAC2C."]
            }
            Sac2cError::NotFound { .. } => Vec::new(),
        }
    }
}

/// Whether a value is a name to look up in `PATH`, rather than a path.
fn is_name(value: &OsStr) -> bool {
    !value.as_encoded_bytes().contains(&b'/')
}

/// Finds the `sac2c` to use, and returns its absolute path.
///
/// It is that of `option` (from `--sac2c`), else that of `variable` (from
/// `KNAPSAC_SAC2C`, where an empty value counts as not set), else `sac2c` in
/// `search_path`, which has the form of `PATH`. A value is read as a shell
/// reads a command: a name without `/` is looked up in `search_path`, and a
/// path with `/` is relative to `current_dir`, which is absolute. The result
/// must be a file that can be run, also outside the test directories.
///
/// ```
/// use knapsac::sac2c::find_sac2c;
/// use knapsac::testing::TestDir;
///
/// let dir = TestDir::new();
/// let sac2c = dir.program("sac2c", "#!/bin/sh\n");
/// let found = find_sac2c(None, None, dir.path().as_os_str(), dir.path()).unwrap();
/// assert_eq!(found, sac2c);
/// ```
pub fn find_sac2c(
    option: Option<&OsStr>,
    variable: Option<&OsStr>,
    search_path: &OsStr,
    current_dir: &Path,
) -> Result<PathBuf, Sac2cError> {
    let given = match (option, variable) {
        (Some(value), _) => Some((value, Sac2cOrigin::Option)),
        (None, Some(value)) if !value.is_empty() => Some((value, Sac2cOrigin::Variable)),
        _ => None,
    };
    let value = given.map_or(OsStr::new("sac2c"), |(value, _)| value);
    // A relative part of `PATH`, like a relative path, is relative to the
    // current directory. An empty part stays empty, and is left out.
    let parts: Vec<PathBuf> = env::split_paths(search_path)
        .map(|part| {
            if part.as_os_str().is_empty() {
                part
            } else {
                current_dir.join(part)
            }
        })
        .collect();
    // The parts came from a value of this form, so they can be joined again.
    let search_path = env::join_paths(parts).unwrap_or_default();
    let found = if is_name(value) {
        find_program(value, &search_path)
    } else {
        find_program(current_dir.join(value).as_os_str(), &search_path)
    };
    found.ok_or_else(|| match given {
        Some((value, origin)) => Sac2cError::NotFound {
            value: value.to_os_string(),
            origin,
        },
        None => Sac2cError::NotInPath,
    })
}
