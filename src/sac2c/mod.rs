//! The SaC compiler `sac2c`: [finding it](find_sac2c) (see "Finding `sac2c`"
//! in `doc/design/building-and-running.md`), [running it](Sac2c::run) in an
//! empty directory (see "The working directory" there), and
//! [the modules that it finds itself](Sac2c::found_modules) (see "A module
//! that `sac2c` finds itself" in `doc/design/versions-and-lock-file.md`),
//! and [the files in its include directories](found::sac2c_headers).
//! The [table of its options](options), [the command line](command_line)
//! that passes them, [the profiles](profile) and [the help](help) are in
//! their own modules.

pub(crate) mod arguments;
pub mod command_line;
#[cfg(test)]
mod command_line_test;
pub mod found;
pub mod help;
#[cfg(test)]
mod help_test;
pub mod options;
#[cfg(test)]
mod options_test;
pub mod profile;
#[cfg(test)]
mod profile_test;
#[cfg(test)]
mod sac2c_test;

use std::env;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{self, ExitStatus};
use std::time::SystemTime;

use crate::file_access::{self, FileAccessError, find_program};
use crate::manifest::identifiers::ModuleName;
use crate::output::Output;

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
    /// A target's name has a character other than an ASCII letter, a digit
    /// or `_`, or is empty or longer than 64 characters.
    #[error(
        "`{name}` is not a valid target: a target's name consists of ASCII letters, digits and `_`, and is at most 64 characters long"
    )]
    InvalidTarget {
        /// The name as it was given.
        name: String,
    },
    /// `sac2c` cannot be started.
    #[error("cannot run `{command}`")]
    Start {
        /// The command with its arguments, such as `sac2c -t seq -C SBI`.
        command: String,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// A call of `sac2c` failed. What it wrote is not in the message, but in
    /// the [details](Sac2cError::details).
    #[error("`{command}` {}", ended(*status))]
    Failed {
        /// The command with its arguments.
        command: String,
        /// How `sac2c` exited.
        status: ExitStatus,
        /// What `sac2c` wrote on standard output and standard error.
        output: String,
    },
    /// A call of `sac2c` wrote output that is not UTF-8.
    #[error("`{command}` gives output that is not UTF-8")]
    NotUtf8 {
        /// The command with its arguments.
        command: String,
    },
    /// A setting of `sac2c -C` that becomes part of a path contains `/`, is
    /// `..`, or is empty, except for `VARIANT`.
    #[error("{command} gives {value:?}, which cannot be part of a path")]
    Setting {
        /// The command with its arguments, such as `sac2c -t seq -C SBI`.
        command: String,
        /// The value, without the line break at the end.
        value: String,
    },
    /// A setting of `sac2c -C` contains a line break or another control
    /// character, so that its end cannot be told from `sac2c`'s output.
    #[error("{command} gives {value:?}, which contains a line break or another control character")]
    ControlCharacter {
        /// The command with its arguments, such as `sac2c -t seq -C SBI`.
        command: String,
        /// The output, without the line break at the end.
        value: String,
    },
    /// Creating, listing or removing a directory failed, or restricted file
    /// access refused it.
    #[error(transparent)]
    FileAccess(#[from] FileAccessError),
}

impl Sac2cError {
    /// The lines that the program prints below the `error:` line: how to give
    /// the location of `sac2c`, if none was given, and the output of a call
    /// that failed.
    pub fn details(&self) -> Vec<&str> {
        match self {
            Sac2cError::NotInPath => {
                vec!["Give its location with --sac2c <path> or KNAPSAC_SAC2C."]
            }
            Sac2cError::Failed { output, .. } => output.lines().collect(),
            Sac2cError::NotFound { .. }
            | Sac2cError::InvalidTarget { .. }
            | Sac2cError::Start { .. }
            | Sac2cError::NotUtf8 { .. }
            | Sac2cError::Setting { .. }
            | Sac2cError::ControlCharacter { .. }
            | Sac2cError::FileAccess(_) => Vec::new(),
        }
    }
}

/// The longest name of a target.
const MAX_TARGET_LENGTH: usize = 64;

/// A target of `sac2c`, such as `seq` or `mt_pth` (see "Targets" in
/// `doc/design/building-and-running.md`): ASCII letters, digits and `_`, at
/// most 64 characters long, because it becomes part of paths.
///
/// ```
/// use knapsac::sac2c::Target;
///
/// assert!(Target::new("default_sbi").is_ok());
/// assert!(Target::new("../x").is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Target(String);

impl Target {
    /// Checks a target's name.
    pub fn new(name: &str) -> Result<Self, Sac2cError> {
        let valid = !name.is_empty()
            && name.len() <= MAX_TARGET_LENGTH
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if valid {
            Ok(Target(name.to_string()))
        } else {
            Err(Sac2cError::InvalidTarget {
                name: name.to_string(),
            })
        }
    }

    /// `default_sbi`, `sac2c`'s own default, the target when neither `-t`
    /// nor the settings give one.
    pub fn default_sbi() -> Self {
        Target(DEFAULT_TARGET.to_string())
    }

    /// The name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The target of `sac2c` without `-t` (`global/globals.mac`).
const DEFAULT_TARGET: &str = "default_sbi";

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The names of the [compiler's own modules](FoundModule::Own), compared
/// without case: the prelude and the module for run-time errors, also of a
/// debug build of `sac2c` (see "The compiler's own modules" in
/// `doc/design/sac-compiler-integration.md`).
const OWN_MODULES: [&str; 4] = ["sacprelude", "rterror", "sacprelude_d", "rterror_d"];

/// The `sac2c` that KnapSaC runs, with the environment variable
/// `SAC_TREE_PATH` that it gives `sac2c` and reads itself.
#[derive(Debug, Clone)]
pub struct Sac2c {
    path: PathBuf,
    sac_tree_path: Option<OsString>,
}

impl Sac2c {
    /// The `sac2c` at `path`, such as [`find_sac2c`] gives, which runs with
    /// `SAC_TREE_PATH` set to `sac_tree_path`, or without it if that is
    /// `None`. The caller reads the variable, as the library never reads the
    /// environment itself.
    ///
    /// # Panics
    ///
    /// If `path` is not absolute, which would be a bug in KnapSaC.
    pub fn new(path: PathBuf, sac_tree_path: Option<OsString>) -> Self {
        assert!(
            path.is_absolute(),
            "the path of sac2c is not absolute: {}",
            path.display()
        );
        Sac2c {
            path,
            sac_tree_path,
        }
    }

    /// The path of `sac2c`.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Runs `sac2c` with `args` in `work_dir`, a new empty directory: a
    /// leftover from an interrupted run is removed first, and the directory
    /// is created before the call and removed after it. `sac2c` then finds
    /// nothing in `.`, which is in its search paths. Paths in `args` must be
    /// absolute.
    ///
    /// The result is what `sac2c` returned, also if it failed: the caller
    /// checks its exit status. With `--verbose`, `output` gets the call.
    ///
    /// # Panics
    ///
    /// If `work_dir` is not absolute, which would be a bug in KnapSaC.
    pub fn run(
        &self,
        args: &[impl AsRef<OsStr>],
        work_dir: &Path,
        output: &Output,
    ) -> Result<process::Output, Sac2cError> {
        new_work_dir(work_dir)?;
        let result = self.run_there(args, work_dir, output);
        file_access::remove_dir_all(work_dir)?;
        result
    }

    /// Runs `sac2c` with `args` in `dir`, which must exist, and keeps the
    /// directory with what `sac2c` left in it, such as the object of a C
    /// file for the call that comes next (see "The working directory" in
    /// `doc/design/building-and-running.md`). Otherwise as [`Sac2c::run`].
    ///
    /// # Panics
    ///
    /// If `dir` is not absolute, which would be a bug in KnapSaC.
    pub fn run_there(
        &self,
        args: &[impl AsRef<OsStr>],
        dir: &Path,
        output: &Output,
    ) -> Result<process::Output, Sac2cError> {
        assert!(
            dir.is_absolute(),
            "the directory for sac2c is not absolute: {}",
            dir.display()
        );
        file_access::check_path(dir)?;
        let mut command = self.command(args, dir);
        output.running(&command);
        command.output().map_err(|source| Sac2cError::Start {
            command: describe(args),
            source,
        })
    }

    /// Runs `sac2c` with `args` in `dir`, with KnapSaC's standard input,
    /// output and error, for `knapsac debug` (see "`knapsac debug`" in
    /// `doc/design/building-and-running.md`). Unlike [`Sac2c::run`], `dir`
    /// is the caller's: it must exist, and is kept afterwards.
    ///
    /// The result is how `sac2c` ended, also if it failed. The caller prints
    /// the call, also without `--verbose`.
    ///
    /// # Panics
    ///
    /// If `dir` is not absolute, which would be a bug in KnapSaC.
    pub fn run_in(
        &self,
        args: &[impl AsRef<OsStr>],
        dir: &Path,
    ) -> Result<process::ExitStatus, Sac2cError> {
        assert!(
            dir.is_absolute(),
            "the directory for sac2c is not absolute: {}",
            dir.display()
        );
        file_access::check_path(dir)?;
        self.command(args, dir)
            .status()
            .map_err(|source| Sac2cError::Start {
                command: describe(args),
                source,
            })
    }

    /// The command that runs `sac2c` with `args` in `dir`, with
    /// `SAC_TREE_PATH` set to that of [`Sac2c::new`], or removed if that is
    /// `None`. The rest of the environment is KnapSaC's own.
    fn command(&self, args: &[impl AsRef<OsStr>], dir: &Path) -> process::Command {
        let mut command = process::Command::new(&self.path);
        command.args(args).current_dir(dir);
        match &self.sac_tree_path {
            Some(value) => command.env("SAC_TREE_PATH", value),
            None => command.env_remove("SAC_TREE_PATH"),
        };
        command
    }

    /// Runs `sac2c -h <page>` for a page of its help, such as `opt`, with
    /// KnapSaC's standard output and error (see "Help" in
    /// `doc/design/sac2c-options.md`). It runs in `current_dir`, not in an
    /// empty directory, because `sac2c` only prints the page and compiles
    /// nothing.
    pub fn help(
        &self,
        page: &OsStr,
        current_dir: &Path,
        output: &Output,
    ) -> Result<(), Sac2cError> {
        let args = [OsStr::new("-h"), page];
        let mut command = self.command(&args, current_dir);
        output.running(&command);
        let status = command.status().map_err(|source| Sac2cError::Start {
            command: describe(&args),
            source,
        })?;
        if status.success() {
            Ok(())
        } else {
            Err(Sac2cError::Failed {
                command: describe(&args),
                status,
                output: String::new(),
            })
        }
    }

    /// The standard output of `sac2c` with `args`, run in the empty directory
    /// `work_dir` as with [`Sac2c::run`], or [`Sac2cError::Failed`] with what
    /// it wrote if it fails.
    fn standard_output(
        &self,
        args: &[&OsStr],
        work_dir: &Path,
        messages: &Output,
    ) -> Result<Vec<u8>, Sac2cError> {
        let output = self.run(args, work_dir, messages)?;
        if !output.status.success() {
            return Err(Sac2cError::Failed {
                command: describe(args),
                status: output.status,
                output: written(&output),
            });
        }
        Ok(output.stdout)
    }

    /// The output of `sac2c -V`, its version, run in the empty directory
    /// `work_dir` as with [`Sac2c::run`]. It is part of the build identity
    /// (see "Build keys" in `doc/design/building-and-running.md`), and its
    /// first line
    /// gives the [warning for another release](command_line::release_warning).
    pub fn version(&self, work_dir: &Path, messages: &Output) -> Result<String, Sac2cError> {
        let args = [OsStr::new("-V")];
        let output = self.standard_output(&args, work_dir, messages)?;
        String::from_utf8(output).map_err(|_| Sac2cError::NotUtf8 {
            command: describe(&args),
        })
    }

    /// The output of `sac2c -t <target> -prsc`, its configuration for the
    /// target, such as the C compiler and its flags and the search paths,
    /// run in the empty directory `work_dir` as with [`Sac2c::run`]. Its
    /// SHA-256 is part of the build identity.
    pub fn configuration(
        &self,
        target: &Target,
        work_dir: &Path,
        messages: &Output,
    ) -> Result<Vec<u8>, Sac2cError> {
        let args = [
            OsStr::new("-t"),
            OsStr::new(target.as_str()),
            OsStr::new("-prsc"),
        ];
        self.standard_output(&args, work_dir, messages)
    }

    /// The setting `name` of `sac2c -t <target> -C <name>`, without the line
    /// break at the end, run in the empty directory `work_dir` as with
    /// [`Sac2c::run`].
    ///
    /// `sac2c` prints the value followed by one `\n`, without quoting it
    /// (`RSCprintConfigEntry` in `src/libsac2c/global/resource.c` of
    /// `sac2c`). A value with a line break could therefore not be told from
    /// other output, so a value with a line break or another control
    /// character is [`Sac2cError::ControlCharacter`].
    pub fn setting(
        &self,
        target: &Target,
        name: &str,
        work_dir: &Path,
        messages: &Output,
    ) -> Result<String, Sac2cError> {
        let args = [
            OsStr::new("-t"),
            OsStr::new(target.as_str()),
            OsStr::new("-C"),
            OsStr::new(name),
        ];
        let output = self.standard_output(&args, work_dir, messages)?;
        let command = describe(&args);
        let mut value = String::from_utf8(output).map_err(|_| Sac2cError::NotUtf8 {
            command: command.clone(),
        })?;
        if value.ends_with('\n') {
            value.pop();
        }
        if value.chars().any(char::is_control) {
            return Err(Sac2cError::ControlCharacter { command, value });
        }
        Ok(value)
    }
}

/// Makes `work_dir` a new empty directory for calls of `sac2c`: a leftover
/// from an interrupted run is removed first.
///
/// # Panics
///
/// If `work_dir` is not absolute, which would be a bug in KnapSaC.
pub fn new_work_dir(work_dir: &Path) -> Result<(), Sac2cError> {
    assert!(
        work_dir.is_absolute(),
        "the directory for sac2c is not absolute: {}",
        work_dir.display()
    );
    if file_access::symlink_metadata(work_dir).is_ok() {
        file_access::remove_dir_all(work_dir)?;
    }
    file_access::create_dir_all(work_dir)?;
    Ok(())
}

/// How a call that failed ended, as the messages word it after the command:
/// `failed with exit code <n>`, or `was killed by signal <n> (<NAME>)` with
/// the names that [`exit_code`](crate::commands::run::exit_code) uses.
pub fn ended(status: ExitStatus) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;

        if let Some(signal) = status.signal() {
            return match crate::commands::run::signal_name(signal) {
                Some(name) => format!("was killed by signal {signal} ({name})"),
                None => format!("was killed by signal {signal}"),
            };
        }
    }
    match status.code() {
        Some(code) => format!("failed with exit code {code}"),
        None => format!("failed ({status})"),
    }
}

/// A call of `sac2c` as the messages show it, such as `sac2c -t seq -C SBI`.
pub(crate) fn describe(args: &[impl AsRef<OsStr>]) -> String {
    let mut command = String::from("sac2c");
    for arg in args {
        command.push(' ');
        command.push_str(&arg.as_ref().to_string_lossy());
    }
    command
}

/// What a call of `sac2c` wrote: its standard output, and then its standard
/// error.
pub(crate) fn written(output: &process::Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    text
}

/// A tree that `sac2c` finds through `sac2crc`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundTree {
    /// The module, from the tree's file name.
    pub module: ModuleName,
    /// The tree, `<dir>/tree/<TARGET_ENV>/<SBI>/lib<module>Tree<variant><ext>`.
    pub path: PathBuf,
    /// Whether the tree has the target's variant. Without a variant, every
    /// tree has it.
    pub has_variant: bool,
    /// Its size in bytes.
    pub size: u64,
    /// Its time of change.
    pub modified: SystemTime,
}

/// The modules that `sac2c` finds itself for a target, from
/// [`Sac2c::found_modules`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundModules {
    /// The trees, in the order of the directories in which `sac2c` searches,
    /// and by name within one directory.
    pub trees: Vec<FoundTree>,
    /// The end of the name of a tree for the target, `Tree<variant><ext>`
    /// with `VARIANT` and `TREE_DLLEXT`, such as `Tree.so`: `sac2c -M`
    /// gives a use of module `X` as `lib<X>Tree<variant><ext>`.
    pub tree_suffix: String,
    /// `tree/<TARGET_ENV>/<SBI>`, where the trees for the target are in a
    /// directory of the search path, and where `sac2c` writes the tree of a
    /// module in the directory of `-o`.
    pub tree_dir: PathBuf,
}

/// A module that `sac2c` finds itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundModule<'a> {
    /// The tree that `sac2c` would load.
    Tree(&'a FoundTree),
    /// One of the compiler's own modules, `sacprelude` and `rterror` and
    /// their forms with `_d`, for which no tree was found.
    Own(&'static str),
}

impl FoundModules {
    /// The module with the name `module`, compared without case, that
    /// `sac2c` finds itself, if there is one: the tree that `sac2c` would
    /// load, with the variant before the trees without it, and in the order
    /// of the search, with the same case first; else one of the compiler's
    /// own modules.
    pub fn find(&self, module: &ModuleName) -> Option<FoundModule<'_>> {
        let folded = module.folded();
        let matching = || {
            self.trees
                .iter()
                .filter(|tree| tree.module.folded() == folded)
        };
        let best = matching()
            .filter(|tree| tree.module == *module)
            .min_by_key(|tree| !tree.has_variant)
            .or_else(|| matching().min_by_key(|tree| !tree.has_variant));
        if let Some(tree) = best {
            return Some(FoundModule::Tree(tree));
        }
        OWN_MODULES
            .into_iter()
            .find(|own| *own == folded)
            .map(FoundModule::Own)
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
