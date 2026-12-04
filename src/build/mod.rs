//! Building: the [build identity](BuildIdentity), which the build keys in
//! the cache and the fingerprints in `target/` contain, the
//! [check of the project's directory](check_project_dir) (see "Build keys"
//! and "Paths" in `doc/design/building-and-running.md`), and the
//! [module graph](graph).

#[cfg(test)]
mod build_test;
pub mod graph;
#[cfg(test)]
mod graph_test;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use crate::cache::keys::ShortHash;
use crate::cache::{CacheError, forbidden_character};
use crate::file_access::FileAccessError;
use crate::manifest::identifiers::{ModuleName, PackageName};
use crate::sac2c::command_line::GivenOption;
use crate::sac2c::options::OptionClass;
use crate::sac2c::{FoundModules, Sac2cError, Target};

/// The format of the builds, the first input of every build identity and
/// build key: a later KnapSaC that builds differently gets new keys.
pub const FORMAT: &str = "1";

/// An error of building.
#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    /// The project's directory contains a character that would break
    /// linking.
    #[error(
        "the project's directory `{}` contains the character {character:?}, which `sac2c` cannot pass to the linker",
        path.display()
    )]
    ForbiddenCharacter {
        /// The project's directory.
        path: PathBuf,
        /// The first character that is not allowed.
        character: char,
    },
    /// `sac2c -M` exited normally with an exit code other than 0 for a
    /// module or program that the build needs.
    #[error("{unit} cannot be scanned: `{command}` failed with exit code {exit_code}")]
    ScanFailed {
        /// The module or program, such as `module Plot in package fft`.
        unit: String,
        /// The call of `sac2c`.
        command: String,
        /// Its exit code.
        exit_code: i32,
        /// What it wrote on standard output and standard error.
        output: String,
    },
    /// A module or program uses a module of a package that its package does
    /// not declare as a dependency.
    #[error("{unit} uses {module}, which {package} does not declare")]
    NotDeclared {
        /// The module or program, such as `module Solve in package solvers`.
        unit: String,
        /// The module that it uses.
        module: ModuleName,
        /// Its package.
        package: PackageName,
        /// Where the module is, and what to do.
        details: Vec<String>,
    },
    /// A module or program uses a module that no package of the build has
    /// and that `sac2c` does not find.
    #[error("{unit} uses {module}, which no package provides")]
    NotProvided {
        /// The module or program, such as `module Solve in package solvers`.
        unit: String,
        /// The module that it uses.
        module: ModuleName,
        /// The file, and why.
        details: Vec<String>,
    },
    /// Modules use each other in a cycle.
    #[error("modules depend on each other in a cycle")]
    Cycle {
        /// One line for each use in the cycle, such as `A (package a) uses B
        /// (package b)`.
        details: Vec<String>,
    },
    /// A scan entry in the cache cannot be read.
    #[error("the scan entry `{}` is not valid: {problem}", path.display())]
    InvalidScanEntry {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        problem: String,
    },
    /// Running `sac2c` failed.
    #[error(transparent)]
    Sac2c(#[from] Sac2cError),
    /// An error of the central cache.
    #[error(transparent)]
    Cache(#[from] CacheError),
    /// Reading or writing a file failed, or restricted file access refused
    /// it.
    #[error(transparent)]
    FileAccess(#[from] FileAccessError),
}

impl BuildError {
    /// The lines that the program prints below the `error:` line.
    pub fn details(&self) -> Vec<&str> {
        match self {
            BuildError::ForbiddenCharacter { .. } => {
                vec!["Move the project to a directory without it."]
            }
            BuildError::ScanFailed { output, .. } => output.lines().collect(),
            BuildError::NotDeclared { details, .. }
            | BuildError::NotProvided { details, .. }
            | BuildError::Cycle { details } => details.iter().map(String::as_str).collect(),
            BuildError::InvalidScanEntry { .. } => {
                vec!["Remove the file, so that the package is scanned again."]
            }
            BuildError::Sac2c(error) => error.details(),
            BuildError::Cache(error) => error.details(),
            BuildError::FileAccess(_) => Vec::new(),
        }
    }
}

/// Checks that the project's directory has no whitespace and none of the
/// characters that the cache's location must not contain, because `sac2c`
/// passes the directories in `target/` to the linker without quotes. Path
/// dependencies are built in the project's `target/`, so only the project's
/// directory matters.
///
/// ```
/// use std::path::Path;
/// use knapsac::build::check_project_dir;
///
/// assert!(check_project_dir(Path::new("/home/me/matrix")).is_ok());
/// assert!(check_project_dir(Path::new("/home/me/my matrix")).is_err());
/// ```
pub fn check_project_dir(path: &Path) -> Result<(), BuildError> {
    match forbidden_character(path) {
        Some(character) => Err(BuildError::ForbiddenCharacter {
            path: path.to_path_buf(),
            character,
        }),
        None => Ok(()),
    }
}

/// A tree that `sac2c` finds through `sac2crc`, as the build identity holds
/// it: its path, its size and its time of change, not its contents.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TreeInput {
    path: PathBuf,
    size: u64,
    modified: SystemTime,
}

/// The build identity: the inputs of a build key that do not depend on the
/// module, which `target/` uses too (see "Build keys" in
/// `doc/design/building-and-running.md`). These are the format, the target,
/// the options of `sac2c` in their order without those that only change the
/// output, the output of `sac2c -V`, the SHA-256 of the output of
/// `sac2c -t <target> -prsc`, and the trees that `sac2c` finds through
/// `sac2crc`. The path of `sac2c` is not part of it.
///
/// ```
/// use knapsac::build::BuildIdentity;
/// use knapsac::sac2c::{FoundModules, Target};
///
/// let none = FoundModules { trees: Vec::new(), tree_suffix: "Tree.so".to_string() };
/// let seq = Target::new("seq").unwrap();
/// let identity = BuildIdentity::new(&seq, &[], "sac2c 2.1.0\n", b"CC: gcc\n", &none);
/// let other = BuildIdentity::new(&seq, &[], "sac2c 2.1.0\n", b"CC: clang\n", &none);
/// assert_ne!(identity.hash(), other.hash());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildIdentity {
    target: Target,
    /// The name of each option and its argument, if it has one, so that
    /// `-O3` and `-O 3` are the same.
    options: Vec<(&'static str, Option<Vec<u8>>)>,
    version: String,
    configuration: [u8; 32],
    trees: Vec<TreeInput>,
}

impl BuildIdentity {
    /// The build identity of a build for `target` with `options`, the
    /// options of the profile and then those of the command line, from what
    /// `sac2c` says about itself: `version`, the output of
    /// [`sac2c -V`](crate::sac2c::Sac2c::version); `configuration`, the
    /// output of [`sac2c -t <target> -prsc`](crate::sac2c::Sac2c::configuration);
    /// and `found`, the trees that it finds for `target`, from
    /// [`found_modules`](crate::sac2c::Sac2c::found_modules).
    pub fn new(
        target: &Target,
        options: &[GivenOption],
        version: &str,
        configuration: &[u8],
        found: &FoundModules,
    ) -> Self {
        let options = options
            .iter()
            .filter(|given| given.option().class != OptionClass::OutputOnly)
            .map(|given| {
                let argument = given
                    .argument()
                    .map(|value| value.as_encoded_bytes().to_vec());
                (given.option().name, argument)
            })
            .collect();
        let trees = found
            .trees
            .iter()
            .map(|tree| TreeInput {
                path: tree.path.clone(),
                size: tree.size,
                modified: tree.modified,
            })
            .collect();
        BuildIdentity {
            target: target.clone(),
            options,
            version: version.to_string(),
            configuration: Sha256::digest(configuration).into(),
            trees,
        }
    }

    /// The target.
    pub fn target(&self) -> &Target {
        &self.target
    }

    /// The inputs, written in their fixed order, as the build keys contain
    /// them. Each text is preceded by its length, and each list by the
    /// number of its elements, so that no two identities give the same
    /// bytes.
    pub fn inputs(&self) -> Vec<u8> {
        let mut inputs = Vec::new();
        write_text(&mut inputs, FORMAT.as_bytes());
        write_text(&mut inputs, self.target.as_str().as_bytes());
        write_number(&mut inputs, self.options.len() as u64);
        for (name, argument) in &self.options {
            write_text(&mut inputs, name.as_bytes());
            match argument {
                Some(argument) => {
                    inputs.push(1);
                    write_text(&mut inputs, argument);
                }
                None => inputs.push(0),
            }
        }
        write_text(&mut inputs, self.version.as_bytes());
        inputs.extend_from_slice(&self.configuration);
        write_number(&mut inputs, self.trees.len() as u64);
        for tree in &self.trees {
            write_text(&mut inputs, OsStr::new(&tree.path).as_encoded_bytes());
            write_number(&mut inputs, tree.size);
            inputs.extend_from_slice(&nanoseconds(tree.modified).to_be_bytes());
        }
        inputs
    }

    /// The first 16 hexadecimal digits of the SHA-256 of the
    /// [inputs](BuildIdentity::inputs), which names a scan entry,
    /// `scan/<package-key>/<commit>/<identity>.toml`.
    pub fn hash(&self) -> ShortHash {
        ShortHash::of(&self.inputs())
    }
}

/// Writes a number of 8 bytes.
fn write_number(inputs: &mut Vec<u8>, number: u64) {
    inputs.extend_from_slice(&number.to_be_bytes());
}

/// Writes a text, preceded by its length.
fn write_text(inputs: &mut Vec<u8>, text: &[u8]) {
    write_number(inputs, text.len() as u64);
    inputs.extend_from_slice(text);
}

/// The nanoseconds from the Unix epoch to `time`, negative before it.
fn nanoseconds(time: SystemTime) -> i128 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_nanos() as i128,
        Err(before) => -(before.duration().as_nanos() as i128),
    }
}
