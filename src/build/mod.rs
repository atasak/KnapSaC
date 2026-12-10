//! Building: the [build identity](BuildIdentity), which the build keys in
//! the cache and the fingerprints in `target/` contain, the
//! [check of the project's directory](check_project_dir) (see "Build keys"
//! and "Paths" in `doc/design/building-and-running.md`), the
//! [module graph](graph), [where each module is built](location), the
//! [fingerprints](fingerprint) in `target/`, the [C files](c_files) and
//! include directories of each module and executable, [compiling](compile)
//! them, and the [build scripts](script).

#[cfg(test)]
mod build_test;
pub mod c_files;
#[cfg(test)]
mod c_files_test;
pub mod compile;
#[cfg(test)]
mod compile_test;
pub mod fingerprint;
pub mod graph;
#[cfg(test)]
mod graph_test;
mod jobs;
pub mod location;
pub mod script;
#[cfg(test)]
mod script_test;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};
use toml_edit::Value;

use crate::cache::keys::{PackageKey, ShortHash};
use crate::cache::manage::civil_date;
use crate::cache::{CacheError, forbidden_character};
use crate::file_access::FileAccessError;
use crate::manifest::configuration::PackagePath;
use crate::manifest::identifiers::{Commit, ModuleName, PackageName};
use crate::sac2c::command_line::GivenOption;
use crate::sac2c::options::OptionClass;
use crate::sac2c::{FoundModules, Sac2cError, Target, ended};

/// The format of the builds, the first input of every build identity and
/// build key: a later KnapSaC that builds differently gets new keys.
pub const FORMAT: &str = "2";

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
    /// A call of `sac2c` that compiles a module or program failed. What it
    /// wrote is not in the message, but in the
    /// [details](BuildError::details).
    #[error("{unit} cannot be compiled: `{command}` {}", ended(*status))]
    CompileFailed {
        /// The module or program, such as `module Twiddle in package fft`.
        unit: String,
        /// The call of `sac2c`, with every argument.
        command: String,
        /// How `sac2c` exited.
        status: ExitStatus,
        /// What it wrote on standard output and standard error.
        output: String,
    },
    /// `sac2c` succeeded, but did not make the tree of the module, for
    /// example because its file declares another module.
    #[error("sac2c did not make the tree of module {module} from `{}`", file.display())]
    NoTree {
        /// The module.
        module: ModuleName,
        /// Its file.
        file: PathBuf,
        /// The tree that is missing.
        tree: PathBuf,
        /// What `sac2c` wrote on standard output and standard error.
        output: String,
    },
    /// A module or program links an object of which neither the C file nor
    /// the object itself is next to its SaC file.
    #[error("{unit} links {object}, which is not there")]
    NoObject {
        /// The module or program, such as `module Twiddle in package fft`.
        unit: String,
        /// The object, as `#pragma linkobj` gives it.
        object: String,
        /// The files that are missing, and what to do.
        details: Vec<String>,
    },
    /// A module or program links an object whose path contains `..` and
    /// whose C file exists, so that the object would be made outside the
    /// working directory.
    #[error("{unit} links {object}, whose C file is not below the directory of its SaC file")]
    ObjectOutside {
        /// The module or program.
        unit: String,
        /// The object, as `#pragma linkobj` gives it.
        object: String,
        /// The C file, and what to do.
        details: Vec<String>,
    },
    /// A module or program links an object whose path contains `..` and
    /// that the output directory of its package's build script holds, so
    /// that its copy could be outside the working directory.
    #[error("{unit} links {object}, which its build script made, but whose path contains `..`")]
    CopiedObjectOutside {
        /// The module or program.
        unit: String,
        /// The object, as `#pragma linkobj` gives it.
        object: String,
        /// The copy, and what to do.
        details: Vec<String>,
    },
    /// Two include directories of one package that a module or program
    /// gets contain a header with the same name.
    #[error("{unit} gets two headers {name}")]
    TwoHeaders {
        /// The module or program.
        unit: String,
        /// The name of the headers, such as `twiddle.h`.
        name: String,
        /// The headers, and what to do.
        details: Vec<String>,
    },
    /// Two directories of libraries for `linkwith` that a module or program
    /// gets, the output directories of two build scripts, contain a library
    /// with the same name.
    #[error("{unit} gets two libraries {name}")]
    TwoLibraries {
        /// The module or program.
        unit: String,
        /// The name of the libraries, such as `fftw` for `libfftw.a`.
        name: String,
        /// The libraries with their packages, and what to do.
        details: Vec<String>,
    },
    /// An include directory of a module or program contains a file with the
    /// name of one in `sac2c`'s include directories.
    #[error("{unit} has a header {name}, which hides that of sac2c")]
    HidesSac2cHeader {
        /// The module or program.
        unit: String,
        /// The name of the file, such as `sac.h`.
        name: String,
        /// The file, that of `sac2c`, and what to do.
        details: Vec<String>,
    },
    /// A build script exited with an exit code other than 0, or a signal
    /// stopped it.
    #[error("the build script of {package} failed: `{command}` {}", ended(*status))]
    ScriptFailed {
        /// The package.
        package: PackageName,
        /// The script's command line.
        command: String,
        /// How the script exited.
        status: ExitStatus,
        /// Its working directory, its variables, and what it wrote on
        /// standard output and standard error.
        details: Vec<String>,
    },
    /// A build script could not be started, for example because the program
    /// of its `#!` line does not exist.
    #[error("the build script of {package} cannot be started: `{command}`: {source}")]
    ScriptStart {
        /// The package.
        package: PackageName,
        /// The script's command line.
        command: String,
        /// Why it could not be started.
        source: std::io::Error,
    },
    /// A build script made something in its output that is not allowed.
    #[error("the build script of {package} made {problem}")]
    ScriptOutput {
        /// The package.
        package: PackageName,
        /// What it made, such as `a symbolic link that leaves its output`.
        problem: &'static str,
        /// The path in the output, and what to do.
        details: Vec<String>,
    },
    /// A build script in `target/` changed the other files of its package.
    #[error("the build script of {package} changed files of the package")]
    ScriptChangedPackage {
        /// The package.
        package: PackageName,
        /// What to do.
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
            BuildError::ScanFailed { output, .. } | BuildError::CompileFailed { output, .. } => {
                output.lines().collect()
            }
            BuildError::NoTree { output, .. } => {
                let mut details: Vec<&str> = output.lines().collect();
                details.push("Check that the file declares the module with the name of the file.");
                details
            }
            BuildError::NotDeclared { details, .. }
            | BuildError::NotProvided { details, .. }
            | BuildError::Cycle { details }
            | BuildError::NoObject { details, .. }
            | BuildError::ObjectOutside { details, .. }
            | BuildError::CopiedObjectOutside { details, .. }
            | BuildError::TwoHeaders { details, .. }
            | BuildError::TwoLibraries { details, .. }
            | BuildError::HidesSac2cHeader { details, .. }
            | BuildError::ScriptFailed { details, .. }
            | BuildError::ScriptOutput { details, .. }
            | BuildError::ScriptChangedPackage { details, .. } => {
                details.iter().map(String::as_str).collect()
            }
            BuildError::ScriptStart { .. } => Vec::new(),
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
/// let none = FoundModules {
///     trees: Vec::new(),
///     tree_suffix: "Tree.so".to_string(),
///     tree_dir: "tree/host/seq".into(),
/// };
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
        self.write_after_format(&mut inputs);
        inputs
    }

    /// The first 16 hexadecimal digits of the SHA-256 of the
    /// [inputs](BuildIdentity::inputs), which names a scan entry,
    /// `scan/<package-key>/<commit>/<identity>.toml`.
    pub fn hash(&self) -> ShortHash {
        ShortHash::of(&self.inputs())
    }

    /// The build key of the module `module` of the package with the key
    /// `package`, in the directory `dir` of its repository at `commit`,
    /// which uses directly the modules with the build keys `uses`: the first
    /// 16 hexadecimal digits of the SHA-256 of the inputs in the order of
    /// the design's table. These are the format, the package key, the
    /// commit, the directory, the module's name, the other inputs of the
    /// build identity, and the build keys of the modules that it uses, in
    /// the order given. They are written as in
    /// [`inputs`](BuildIdentity::inputs).
    ///
    /// ```
    /// use knapsac::build::BuildIdentity;
    /// use knapsac::cache::keys::{PackageKey, ShortHash};
    /// use knapsac::manifest::configuration::PackagePath;
    /// use knapsac::manifest::git_url::GitUrl;
    /// use knapsac::manifest::identifiers::{Commit, ModuleName, PackageName};
    /// use knapsac::sac2c::{FoundModules, Target};
    ///
    /// let none = FoundModules {
    ///     trees: Vec::new(),
    ///     tree_suffix: "Tree.so".to_string(),
    ///     tree_dir: "tree/host/seq".into(),
    /// };
    /// let seq = Target::new("seq").unwrap();
    /// let identity = BuildIdentity::new(&seq, &[], "sac2c 2.1.0\n", b"CC: gcc\n", &none);
    /// let url = GitUrl::new("https://gitlab.com/sac/fft.git").unwrap();
    /// let package = PackageKey::new(&PackageName::new("fft").unwrap(), &url);
    /// let commit = Commit::new("a4e17c3b90d25f68e1b7c4a09d3f62e85b1c7a40").unwrap();
    /// let dir = PackagePath::new(".").unwrap();
    /// let twiddle = ModuleName::new("Twiddle").unwrap();
    /// let fft = ModuleName::new("Fft").unwrap();
    /// let key = identity.build_key(&package, &commit, &dir, &twiddle, &[]);
    /// let other = identity.build_key(&package, &commit, &dir, &fft, &[&key]);
    /// assert_ne!(key, other);
    /// ```
    pub fn build_key(
        &self,
        package: &PackageKey,
        commit: &Commit,
        dir: &PackagePath,
        module: &ModuleName,
        uses: &[&ShortHash],
    ) -> ShortHash {
        let mut inputs = Vec::new();
        write_text(&mut inputs, FORMAT.as_bytes());
        write_text(&mut inputs, package.as_str().as_bytes());
        write_text(&mut inputs, commit.as_str().as_bytes());
        write_text(&mut inputs, dir.as_str().as_bytes());
        write_text(&mut inputs, module.as_str().as_bytes());
        self.write_after_format(&mut inputs);
        write_number(&mut inputs, uses.len() as u64);
        for key in uses {
            write_text(&mut inputs, key.as_str().as_bytes());
        }
        ShortHash::of(&inputs)
    }

    /// The text of `build.toml` in the build entry of a module, which
    /// records the inputs of its [build key](BuildIdentity::build_key), with
    /// the arguments of that function, in the order of the design's table
    /// (see "In the cache" in `doc/design/building-and-running.md`).
    /// `options` are those that the build was given, from which the identity
    /// was made: the file shows each as it was given, without those that only
    /// change the output. `uses` gives each module that it uses directly
    /// with its build key.
    fn build_toml(
        &self,
        package: &PackageKey,
        commit: &Commit,
        dir: &PackagePath,
        module: &ModuleName,
        options: &[GivenOption],
        uses: &[(&ModuleName, &ShortHash)],
    ) -> String {
        let options: Vec<String> = options
            .iter()
            .filter(|given| given.option().class != OptionClass::OutputOnly)
            .map(|given| toml_string(&given.to_string()))
            .collect();
        let mut text = format!("format = {FORMAT}\n");
        for (field, value) in [
            ("package-key", package.as_str()),
            ("commit", commit.as_str()),
            ("dir", dir.as_str()),
            ("module", module.as_str()),
            ("target", self.target.as_str()),
        ] {
            text.push_str(&format!("{field} = {}\n", toml_string(value)));
        }
        text.push_str(&format!("options = [{}]\n", options.join(", ")));
        text.push_str(&format!("sac2c-version = {}\n", toml_string(&self.version)));
        text.push_str(&format!(
            "configuration = {}\n",
            toml_string(&hex(&self.configuration))
        ));
        for tree in &self.trees {
            text.push_str(&format!(
                "\n[[tree]]\npath = {}\nsize = {}\nmodified = {}\n",
                toml_string(&tree.path.to_string_lossy()),
                tree.size,
                utc_time(tree.modified)
            ));
        }
        text.push_str("\n[uses]\n");
        for (name, key) in uses {
            text.push_str(&format!("{name} = {}\n", toml_string(key.as_str())));
        }
        text
    }

    /// Writes the inputs after the format: the target, the options, the
    /// version, the configuration and the trees.
    fn write_after_format(&self, inputs: &mut Vec<u8>) {
        write_text(inputs, self.target.as_str().as_bytes());
        write_number(inputs, self.options.len() as u64);
        for (name, argument) in &self.options {
            write_text(inputs, name.as_bytes());
            match argument {
                Some(argument) => {
                    inputs.push(1);
                    write_text(inputs, argument);
                }
                None => inputs.push(0),
            }
        }
        write_text(inputs, self.version.as_bytes());
        inputs.extend_from_slice(&self.configuration);
        write_number(inputs, self.trees.len() as u64);
        for tree in &self.trees {
            write_text(inputs, OsStr::new(&tree.path).as_encoded_bytes());
            write_number(inputs, tree.size);
            inputs.extend_from_slice(&nanoseconds(tree.modified).to_be_bytes());
        }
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

/// The hexadecimal digits of a hash, in lowercase.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A string as TOML writes it, quoted and escaped.
fn toml_string(value: &str) -> String {
    Value::from(value).to_string()
}

/// `time` as a TOML date-time in UTC, which is RFC 3339, such as
/// `2026-11-30T09:12:44.25Z`, with the fraction of a second only if there is
/// one.
fn utc_time(time: SystemTime) -> String {
    const NANOSECONDS: i128 = 1_000_000_000;
    const SECONDS: i128 = 86_400;
    let nanoseconds = nanoseconds(time);
    let seconds = nanoseconds.div_euclid(NANOSECONDS);
    let fraction = nanoseconds.rem_euclid(NANOSECONDS);
    let in_day = seconds.rem_euclid(SECONDS);
    let day = i64::try_from(seconds.div_euclid(SECONDS)).expect("a SystemTime fits in i64 days");
    let (year, month, day_of_month) = civil_date(day);
    let mut text = format!(
        "{year:04}-{month:02}-{day_of_month:02}T{:02}:{:02}:{:02}",
        in_day / 3600,
        in_day / 60 % 60,
        in_day % 60
    );
    if fraction != 0 {
        let digits = format!("{fraction:09}");
        text.push('.');
        text.push_str(digits.trim_end_matches('0'));
    }
    text.push('Z');
    text
}

/// The nanoseconds from the Unix epoch to `time`, negative before it.
fn nanoseconds(time: SystemTime) -> i128 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_nanos() as i128,
        Err(before) => -(before.duration().as_nanos() as i128),
    }
}
