//! The command line of `knapsac build`, `knapsac run` and `knapsac debug`,
//! and the options of `sac2c` that they pass, from the command line and from
//! [profiles](Profile) (see "The command line", "Classes of options",
//! "Paths", "Profiles", "Help" and "The version" in
//! `doc/design/sac2c-options.md`).
//!
//! [`split`] takes the words apart, [`check`] checks the class of each option
//! of `sac2c` for the command, and [`build_options`] puts the options of a
//! profile before those of the command line.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::Path;

use crate::manifest::configuration::{Executable, Package, Profile};
use crate::manifest::identifiers::{IdentifierError, ProfileName};
#[cfg(doc)]
use crate::sac2c::Sac2cError;
use crate::sac2c::Target;
use crate::sac2c::options::{OptionClass, OptionKind, OptionValues, RELEASE, Sac2cOption, TABLE};

/// A command that passes options to `sac2c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKind {
    /// `knapsac build`.
    Build,
    /// `knapsac run`.
    Run,
    /// `knapsac debug`.
    Debug,
}

impl CommandKind {
    /// The command's name, such as `build`.
    pub fn name(self) -> &'static str {
        match self {
            CommandKind::Build => "build",
            CommandKind::Run => "run",
            CommandKind::Debug => "debug",
        }
    }
}

/// The options that choose the target, which KnapSaC reads itself.
const TARGET_OPTIONS: [&str; 2] = ["t", "target"];
/// The options that ask for help, which KnapSaC reads itself.
const HELP_OPTIONS: [&str; 2] = ["h", "help"];
/// The options whose relative path KnapSaC makes absolute.
const PATH_OPTIONS: [&str; 2] = ["E", "cppI"];

/// An error of the options of `sac2c`, on the command line or in a profile.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OptionError {
    /// A word with one dash that matches no option of the table.
    #[error("unknown option of sac2c: {word}")]
    Unknown {
        /// The word as it was given.
        word: String,
        /// The command, for the hint to its help.
        command: CommandKind,
    },
    /// An option without its argument, at the end or before a word with a
    /// dash.
    #[error("{option} needs an argument")]
    MissingArgument {
        /// The option, such as `-O`.
        option: String,
    },
    /// An argument that is not one of the option's choices.
    #[error("{given}: {value} is not a choice of {option}")]
    Choice {
        /// The option as it was given, such as `-mt_bind x`.
        given: String,
        /// The argument.
        value: String,
        /// The option, such as `-mt_bind`.
        option: String,
        /// The choices.
        choices: &'static [&'static str],
    },
    /// A character that is not one of the option's flags.
    #[error("{given}: {flag} is not a flag of {option}")]
    Flag {
        /// The option as it was given, such as `-check x`.
        given: String,
        /// The first character that is not a flag.
        flag: char,
        /// The option, such as `-check`.
        option: String,
        /// The flags.
        flags: &'static str,
    },
    /// An option of a class that the command refuses.
    #[error("{}", refusal(*class, option, *command))]
    Refused {
        /// The option, such as `-b`.
        option: String,
        /// Its class.
        class: OptionClass,
        /// The command that refuses it.
        command: CommandKind,
    },
    /// A debug option of `sac2c` in the profile of `knapsac debug`, which
    /// builds what the unit uses as `knapsac build` does without `--debug`.
    #[error(
        "{option} exists only in a debug build of sac2c, so knapsac debug does not accept it in a profile: what the unit uses is built as knapsac build builds it, without --debug"
    )]
    DebugInProfile {
        /// The option, such as `-d`.
        option: String,
    },
    /// `--profile` names a profile that `KnapSaC.toml` does not have.
    #[error("there is no `[profile.{0}]` in KnapSaC.toml")]
    UnknownProfile(ProfileName),
    /// `-t`, `-target`, `-h` or `-help` in a profile.
    #[error("{0} is read by KnapSaC, not by sac2c, so it cannot be in a profile")]
    ReadByKnapsac(String),
    /// A word without a dash in a profile.
    #[error("`{0}` is not an option of sac2c")]
    NotAnOption(String),
    /// An error in a profile. The program prints the error in the same
    /// line, so it is not a `source`.
    #[error("[profile.{profile}] in KnapSaC.toml: {error}")]
    Profile {
        /// The profile.
        profile: ProfileName,
        /// The error in it.
        error: Box<OptionError>,
    },
    /// A target of `-t` whose name breaks the rules of [`Target::new`]. The
    /// message is that of [`Sac2cError::InvalidTarget`].
    #[error("{0}")]
    InvalidTarget(String),
    /// `-t` more than once for `knapsac run` or `knapsac debug`, which take
    /// one target.
    #[error("knapsac {} takes one target, but -t is given {count} times", command.name())]
    SeveralTargets {
        /// The command.
        command: CommandKind,
        /// How often `-t` or `-target` is given.
        count: usize,
    },
}

/// The message of an option of a refused class.
fn refusal(class: OptionClass, option: &str, command: CommandKind) -> String {
    let name = command.name();
    match class {
        OptionClass::Never => {
            format!("{option} writes into sac2c's installation, so KnapSaC never passes it")
        }
        OptionClass::NoEffect => format!("{option} has no effect in sac2c"),
        OptionClass::Debug => format!(
            "{option} exists only in a debug build of sac2c, so knapsac {name} accepts it only with --debug"
        ),
        OptionClass::ControlledByKnapsac => {
            format!("{option} is controlled by KnapSaC, so knapsac {name} does not accept it")
        }
        OptionClass::StopsBuild => {
            format!("{option} stops the build, so knapsac {name} does not accept it")
        }
        OptionClass::Internal => {
            format!("{option} is internal to sac2c, so knapsac {name} does not accept it")
        }
        OptionClass::Allowed | OptionClass::OutputOnly => {
            unreachable!("{option} of an allowed class is refused")
        }
    }
}

impl OptionError {
    /// The lines that the program prints below the `error:` line: the hint
    /// to the help, the choices or flags, or what to use instead.
    pub fn details(&self) -> Vec<String> {
        match self {
            OptionError::Unknown { command, .. } => vec![format!(
                "KnapSaC knows the options of sac2c {RELEASE}. See `knapsac {} -h`.",
                command.name()
            )],
            OptionError::Choice {
                option, choices, ..
            } => vec![format!(
                "The choices of {option} are {}.",
                listing(choices.iter().copied())
            )],
            OptionError::Flag { option, flags, .. } => {
                let flags: Vec<String> = flags.chars().map(String::from).collect();
                vec![format!(
                    "The flags of {option} are {}.",
                    listing(flags.iter().map(String::as_str))
                )]
            }
            OptionError::Refused { option, class, .. } => match class {
                OptionClass::NoEffect => {
                    vec!["For the preprocessor's include path, use -cppI.".to_string()]
                }
                OptionClass::ControlledByKnapsac
                | OptionClass::StopsBuild
                | OptionClass::Internal
                | OptionClass::Debug => {
                    vec![format!(
                        "To debug sac2c, use `knapsac debug <unit> {option} …`."
                    )]
                }
                OptionClass::Allowed | OptionClass::OutputOnly | OptionClass::Never => Vec::new(),
            },
            OptionError::DebugInProfile { option } => vec![format!(
                "To pass it only to the call on the unit, use `knapsac debug <unit> {option} …`."
            )],
            OptionError::Profile { error, .. } => error.details(),
            OptionError::MissingArgument { .. }
            | OptionError::UnknownProfile(_)
            | OptionError::ReadByKnapsac(_)
            | OptionError::NotAnOption(_)
            | OptionError::InvalidTarget(_) => Vec::new(),
            OptionError::SeveralTargets { .. } => {
                vec!["To build several targets at once, use `knapsac build`.".to_string()]
            }
        }
    }
}

/// `a, b and c`.
fn listing<'a>(items: impl Iterator<Item = &'a str>) -> String {
    let items: Vec<&str> = items.collect();
    match items.as_slice() {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// An option of `sac2c` as it was given, with its argument, if it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GivenOption {
    option: &'static Sac2cOption,
    argument: Option<OsString>,
    joined: bool,
}

impl GivenOption {
    /// The option of the table.
    pub fn option(&self) -> &'static Sac2cOption {
        self.option
    }

    /// The argument, if it has one, with the path of `-E` or `-cppI` made
    /// absolute.
    pub fn argument(&self) -> Option<&OsStr> {
        self.argument.as_deref()
    }

    /// The words that are passed to `sac2c`, as they were written: one word,
    /// such as `-O3`, or two, such as `-O` and `3`. Only a path is changed.
    pub fn words(&self) -> Vec<OsString> {
        let mut name = OsString::from("-");
        name.push(self.option.name);
        match &self.argument {
            Some(argument) if self.joined => {
                name.push(argument);
                vec![name]
            }
            Some(argument) => vec![name, argument.clone()],
            None => vec![name],
        }
    }

    /// The option's name with its dash, such as `-O`.
    fn dashed(&self) -> String {
        format!("-{}", self.option.name)
    }
}

impl fmt::Display for GivenOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words: Vec<String> = self
            .words()
            .iter()
            .map(|word| word.to_string_lossy().into_owned())
            .collect();
        f.write_str(&words.join(" "))
    }
}

/// What the help options ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelpRequest {
    /// `-h`, `-help` or `--help`: KnapSaC's help.
    Knapsac,
    /// `-h <page>` or `-h<page>`: a page of `sac2c`'s help.
    Page(OsString),
}

/// The words of a command line, taken apart by [`split`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommandLine {
    /// The words for KnapSaC's own parser, in their order: the options with
    /// two dashes with their values, the command's argument, and `--` with
    /// the words after it.
    pub knapsac: Vec<OsString>,
    /// The targets of `-t` and `-target`, in their order, as given. Their
    /// names are not checked yet.
    pub targets: Vec<OsString>,
    /// The options of `sac2c`, in their order, with their paths made
    /// absolute.
    pub options: Vec<GivenOption>,
    /// The help, if it was asked for: the first of `-h`, `-help` and
    /// `--help`. After it, only KnapSaC's own options are read.
    pub help: Option<HelpRequest>,
}

/// Takes the words after the command apart, as `doc/design/sac2c-options.md`
/// describes in "The command line".
///
/// A word with two dashes is KnapSaC's own, followed by its value if
/// `takes_value` says so for its name without the dashes, unless the value is
/// joined with `=`. A word with one dash is found in the table first, by
/// prefix as `sac2c` does, and only then read as `-t`, `-target`, `-h` or
/// `-help`. A relative path of `-E` or `-cppI` is made absolute against
/// `current_dir`. Each option's name and its choice or flag characters are
/// checked here, its class by [`check`]. Words after `--` are left as they
/// are. After the first help option, only the words with two dashes are
/// read, so that `--sac2c` may follow `-h <page>`.
///
/// ```
/// use std::ffi::OsString;
/// use std::path::Path;
/// use knapsac::sac2c::command_line::{CommandKind, split};
///
/// let words: Vec<OsString> = ["-trace", "a", "--jobs", "4", "-tseq"].map(OsString::from).into();
/// let line = split(&words, CommandKind::Build, &|name| name == "jobs", Path::new("/p")).unwrap();
/// assert_eq!(line.knapsac, ["--jobs", "4"]);
/// assert_eq!(line.targets, ["seq"]);
/// assert_eq!(line.options[0].to_string(), "-trace a");
/// ```
pub fn split(
    words: &[OsString],
    command: CommandKind,
    takes_value: &dyn Fn(&str) -> bool,
    current_dir: &Path,
) -> Result<CommandLine, OptionError> {
    let mut line = CommandLine::default();
    let mut index = 0;
    while index < words.len() {
        let word = &words[index];
        let bytes = word.as_encoded_bytes();
        if bytes == b"--" {
            if line.help.is_none() {
                line.knapsac.extend(words[index..].iter().cloned());
            }
            break;
        }
        if let Some(name) = bytes.strip_prefix(b"--") {
            index += 1;
            if name == b"help" {
                line.help.get_or_insert(HelpRequest::Knapsac);
                continue;
            }
            line.knapsac.push(word.clone());
            let name = String::from_utf8_lossy(name);
            if !name.contains('=') && takes_value(&name) && index < words.len() {
                line.knapsac.push(words[index].clone());
                index += 1;
            }
            continue;
        }
        if line.help.is_some() {
            // After the help, only KnapSaC's own options are read, such as
            // `--sac2c` for `-h <page>`.
            index += 1;
            continue;
        }
        if !bytes.starts_with(b"-") {
            line.knapsac.push(word.clone());
            index += 1;
            continue;
        }
        let (given, used) = match_word(word, words.get(index + 1), command)?;
        index += used;
        let name = given.option.name;
        if TARGET_OPTIONS.contains(&name) {
            line.targets
                .push(given.argument.expect("-t has an argument"));
        } else if HELP_OPTIONS.contains(&name) {
            line.help = Some(match given.argument {
                Some(page) => HelpRequest::Page(page),
                None => HelpRequest::Knapsac,
            });
        } else {
            line.options.push(absolute(given, current_dir));
        }
    }
    Ok(line)
}

/// Finds the option of `word`, which starts with one dash, in the table, as
/// `CheckOption` and `StringEqual` in `sac2c`'s `getoptions.h` do, and
/// checks its argument. The result has the number of words that it used: 1,
/// or 2 if `next` is its argument.
fn match_word(
    word: &OsStr,
    next: Option<&OsString>,
    command: CommandKind,
) -> Result<(GivenOption, usize), OptionError> {
    let rest = &word.as_encoded_bytes()[1..];
    for option in TABLE {
        let name = option.name.as_bytes();
        let given = match option.kind {
            OptionKind::Flag => (rest == name).then_some((None, false, 1)),
            OptionKind::Fixed => {
                if rest != name {
                    continue;
                }
                let Some(next) = next else {
                    return Err(missing(option));
                };
                Some((Some(next.clone()), false, 2))
            }
            OptionKind::Argument | OptionKind::OptionalArgument => {
                let Some(joined) = rest.strip_prefix(name) else {
                    continue;
                };
                if !joined.is_empty() {
                    // SAFETY: `joined` follows the ASCII name and the dash
                    // in a word from `as_encoded_bytes`, so it starts at a
                    // boundary of valid UTF-8.
                    let joined = unsafe { OsStr::from_encoded_bytes_unchecked(joined) };
                    Some((Some(joined.to_os_string()), true, 1))
                } else {
                    match next {
                        Some(next) if !next.as_encoded_bytes().starts_with(b"-") => {
                            Some((Some(next.clone()), false, 2))
                        }
                        _ if option.kind == OptionKind::Argument => return Err(missing(option)),
                        _ => Some((None, false, 1)),
                    }
                }
            }
        };
        let Some((argument, joined, used)) = given else {
            continue;
        };
        let given = GivenOption {
            option,
            argument,
            joined,
        };
        check_values(&given)?;
        return Ok((given, used));
    }
    Err(OptionError::Unknown {
        word: word.to_string_lossy().into_owned(),
        command,
    })
}

fn missing(option: &Sac2cOption) -> OptionError {
    OptionError::MissingArgument {
        option: format!("-{}", option.name),
    }
}

/// Checks the argument of an option with choices or flag characters. A
/// choice is compared without case, as `ARG_CHOICE` does, and each flag
/// character exactly, as `ARG_FLAGMASK` does.
fn check_values(given: &GivenOption) -> Result<(), OptionError> {
    let Some(argument) = &given.argument else {
        return Ok(());
    };
    let bytes = argument.as_encoded_bytes();
    match given.option.values {
        OptionValues::Any => Ok(()),
        OptionValues::Choices(choices) => {
            if choices
                .iter()
                .any(|choice| choice.as_bytes().eq_ignore_ascii_case(bytes))
            {
                Ok(())
            } else {
                Err(OptionError::Choice {
                    given: given.to_string(),
                    value: argument.to_string_lossy().into_owned(),
                    option: given.dashed(),
                    choices,
                })
            }
        }
        OptionValues::Flags(flags) => {
            let text = argument.to_string_lossy();
            match text.chars().find(|c| !c.is_ascii() || !flags.contains(*c)) {
                None => Ok(()),
                Some(flag) => Err(OptionError::Flag {
                    given: given.to_string(),
                    flag,
                    option: given.dashed(),
                    flags,
                }),
            }
        }
    }
}

/// The option with its path made absolute against `base`, if it is an
/// option with a path and the path is relative and not empty.
fn absolute(mut given: GivenOption, base: &Path) -> GivenOption {
    if PATH_OPTIONS.contains(&given.option.name)
        && let Some(argument) = &given.argument
        && !argument.is_empty()
    {
        given.argument = Some(base.join(argument).into_os_string());
    }
    given
}

/// Checks the class of each option for `command`, with `--debug` if `debug`
/// (see "Classes of options" in `doc/design/sac2c-options.md`).
pub fn check(
    options: &[GivenOption],
    command: CommandKind,
    debug: bool,
) -> Result<(), OptionError> {
    for given in options {
        let class = given.option.class;
        let allowed = match class {
            OptionClass::Allowed | OptionClass::OutputOnly => true,
            OptionClass::Never | OptionClass::NoEffect => false,
            OptionClass::Debug => debug || command == CommandKind::Debug,
            OptionClass::ControlledByKnapsac | OptionClass::StopsBuild | OptionClass::Internal => {
                command == CommandKind::Debug
            }
        };
        if !allowed {
            return Err(OptionError::Refused {
                option: given.dashed(),
                class,
                command,
            });
        }
    }
    Ok(())
}

/// Checks the name of each target of `-t` and `-target`, as [`split`] gave
/// them, and that `knapsac run` and `knapsac debug` have at most one (see
/// "Targets" in `doc/design/building-and-running.md`). A target given twice
/// counts once, so that it is built once. The result keeps the order of the
/// command line.
///
/// ```
/// use std::ffi::OsString;
/// use knapsac::sac2c::command_line::{CommandKind, check_targets};
///
/// let given: Vec<OsString> = ["seq", "mt_pth", "seq"].map(OsString::from).into();
/// let targets = check_targets(&given, CommandKind::Build).unwrap();
/// assert_eq!(targets.len(), 2);
/// assert!(check_targets(&given, CommandKind::Run).is_err());
/// assert!(check_targets(&[OsString::from("../x")], CommandKind::Build).is_err());
/// ```
pub fn check_targets(given: &[OsString], command: CommandKind) -> Result<Vec<Target>, OptionError> {
    let mut targets: Vec<Target> = Vec::new();
    for name in given {
        let name = name.to_string_lossy();
        let target =
            Target::new(&name).map_err(|error| OptionError::InvalidTarget(error.to_string()))?;
        if !targets.contains(&target) {
            targets.push(target);
        }
    }
    if command != CommandKind::Build && targets.len() > 1 {
        return Err(OptionError::SeveralTargets {
            command,
            count: given.len(),
        });
    }
    Ok(targets)
}

/// The targets of a command: those of the command line, as
/// [`check_targets`] gives them; else `target` of the settings file, if it
/// has one; else [`default_sbi`](Target::default_sbi).
pub fn choose_targets(command_line: Vec<Target>, setting: Option<&Target>) -> Vec<Target> {
    if !command_line.is_empty() {
        return command_line;
    }
    vec![setting.cloned().unwrap_or_else(Target::default_sbi)]
}

/// The value of `--profile`: `default`, which means no profile, or the name
/// of a profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileChoice {
    /// `--profile default`.
    Default,
    /// `--profile <name>`.
    Named(ProfileName),
}

impl std::str::FromStr for ProfileChoice {
    type Err = IdentifierError;

    fn from_str(text: &str) -> Result<Self, IdentifierError> {
        if text == "default" {
            Ok(ProfileChoice::Default)
        } else {
            ProfileName::new(text).map(ProfileChoice::Named)
        }
    }
}

/// The profile that the project's library, if `executable` is `None`, or an
/// executable of the project is built with: that of `--profile` if it is
/// given, else the executable's own, else none. `--profile default` means
/// none (see "Profiles" in `doc/design/sac2c-options.md`).
///
/// Only the project's profiles count: `package` is the project's, and the
/// profiles of dependencies are never read.
pub fn choose_profile<'a>(
    package: &'a Package,
    given: Option<&'a ProfileChoice>,
    executable: Option<&'a Executable>,
) -> Result<Option<&'a ProfileName>, OptionError> {
    match given {
        Some(ProfileChoice::Default) => Ok(None),
        Some(ProfileChoice::Named(name)) => {
            if package.profiles.contains_key(name) {
                Ok(Some(name))
            } else {
                Err(OptionError::UnknownProfile(name.clone()))
            }
        }
        None => Ok(executable.and_then(|executable| executable.profile.as_ref())),
    }
}

/// The options of `sac2c` for a build with `profile` of the project's
/// `package`: the profile's options first, with their paths made absolute
/// against `project_dir`, then those of the command line. The profile is
/// read and checked here, so a profile that no build uses is never checked.
///
/// For [`CommandKind::Debug`], the profile is checked as for
/// [`CommandKind::Build`] without `--debug`, because what the unit uses is
/// built as `knapsac build` builds it, and a debug option of `sac2c` in it
/// is [`OptionError::DebugInProfile`].
///
/// # Panics
///
/// If `package` has no `profile`, which [`choose_profile`] and the checks of
/// `KnapSaC.toml` rule out.
pub fn build_options(
    package: &Package,
    profile: Option<&ProfileName>,
    project_dir: &Path,
    command_line: &[GivenOption],
    command: CommandKind,
    debug: bool,
) -> Result<Vec<GivenOption>, OptionError> {
    let mut options = Vec::new();
    if let Some(name) = profile {
        let in_profile = |error| OptionError::Profile {
            profile: name.clone(),
            error: Box::new(error),
        };
        let profile = package
            .profiles
            .get(name)
            .unwrap_or_else(|| panic!("the package has no profile {name}"));
        let read = profile_options(profile, project_dir, command).map_err(in_profile)?;
        let checked = if command == CommandKind::Debug {
            check(&read, CommandKind::Build, false).map_err(|error| match error {
                OptionError::Refused {
                    option,
                    class: OptionClass::Debug,
                    ..
                } => OptionError::DebugInProfile { option },
                error => error,
            })
        } else {
            check(&read, command, debug)
        };
        checked.map_err(in_profile)?;
        options = read;
    }
    options.extend_from_slice(command_line);
    Ok(options)
}

/// The options of a profile, as on the command line, but without KnapSaC's
/// own options, targets, help or other words.
fn profile_options(
    profile: &Profile,
    project_dir: &Path,
    command: CommandKind,
) -> Result<Vec<GivenOption>, OptionError> {
    let words: Vec<OsString> = profile.sac2c.iter().map(OsString::from).collect();
    let mut options = Vec::new();
    let mut index = 0;
    while index < words.len() {
        let word = &words[index];
        if !word.as_encoded_bytes().starts_with(b"-") {
            return Err(OptionError::NotAnOption(
                word.to_string_lossy().into_owned(),
            ));
        }
        let (given, used) = match_word(word, words.get(index + 1), command)?;
        index += used;
        let name = given.option.name;
        if TARGET_OPTIONS.contains(&name) || HELP_OPTIONS.contains(&name) {
            return Err(OptionError::ReadByKnapsac(given.dashed()));
        }
        options.push(absolute(given, project_dir));
    }
    Ok(options)
}

/// The warning when the installed `sac2c` is another release than the one
/// whose options KnapSaC knows, from the output of `sac2c -V`, such as
/// `sac2c 2.1.0-PuurGeluk-327-g0665` on its first line (see "The version" in
/// `doc/design/sac2c-options.md`). A development build of the same release
/// gives no warning. The caller prints it once per command.
///
/// ```
/// use knapsac::sac2c::command_line::release_warning;
///
/// assert_eq!(release_warning("sac2c 2.1.0-PuurGeluk-327-g0665\nbuild-type: DEBUG\n"), None);
/// assert_eq!(
///     release_warning("sac2c 2.2.0-Next\n").unwrap(),
///     "sac2c 2.2.0 is installed, but this KnapSaC knows the options of sac2c 2.1.0"
/// );
/// ```
pub fn release_warning(version_output: &str) -> Option<String> {
    let first = version_output.lines().next().unwrap_or("");
    let version = first.split_whitespace().nth(1).unwrap_or(first);
    let version = version.strip_prefix('v').unwrap_or(version);
    let release = version.split('-').next().unwrap_or(version);
    (release != RELEASE).then(|| {
        format!(
            "sac2c {release} is installed, but this KnapSaC knows the options of sac2c {RELEASE}"
        )
    })
}

/// The longest line of the [help](help).
const HELP_WIDTH: usize = 80;

/// The part of the help of `command` after KnapSaC's own options: `-t` and
/// the options of `sac2c` from the table by name, grouped by class (see
/// "Help" in `doc/design/sac2c-options.md`).
pub fn help(command: CommandKind) -> String {
    let name = command.name();
    let several = if command == CommandKind::Build {
        "\n          It can be given several times."
    } else {
        ""
    };
    let mut text = format!(
        "Target:\n  -t <name>, -target <name>\n          The target of sac2c, such as seq or mt_pth.{several}\n\n\
         Options of sac2c {RELEASE}, read by prefix as sac2c reads them.\n\
         `knapsac {name} -h <page>` shows a page of sac2c's help, such as `-h opt`.\n"
    );
    let debug = command == CommandKind::Debug;
    let groups = [
        (OptionClass::Allowed, "Allowed"),
        (
            OptionClass::OutputOnly,
            "Output only, left out of the build key",
        ),
        (
            OptionClass::Debug,
            if debug {
                "Debug, only in a debug build of sac2c"
            } else {
                "Debug, only with --debug"
            },
        ),
        (
            OptionClass::ControlledByKnapsac,
            "Controlled by KnapSaC, only in knapsac debug",
        ),
        (
            OptionClass::StopsBuild,
            "Stop or replace the build, only in knapsac debug",
        ),
        (
            OptionClass::Internal,
            "Internal to sac2c, only in knapsac debug",
        ),
        (OptionClass::Never, "Never"),
        (
            OptionClass::NoEffect,
            "No effect; use -cppI for the preprocessor's include path",
        ),
    ];
    for (class, heading) in groups {
        text.push_str(&format!("\n{heading}:\n"));
        let mut line = String::new();
        for option in TABLE.iter().filter(|option| {
            option.class == class
                && !TARGET_OPTIONS.contains(&option.name)
                && !HELP_OPTIONS.contains(&option.name)
        }) {
            let word = format!("-{}", option.name);
            if !line.is_empty() && line.len() + 1 + word.len() > HELP_WIDTH {
                text.push_str(&line);
                text.push('\n');
                line.clear();
            }
            if line.is_empty() {
                line.push_str("  ");
            } else {
                line.push(' ');
            }
            line.push_str(&word);
        }
        text.push_str(&line);
        text.push('\n');
    }
    text
}
