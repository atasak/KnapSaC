//! The profiles of a project, which give options of `sac2c` to a build (see
//! "Profiles" in `doc/design/sac2c-options.md`): [`choose_profile`] chooses
//! the profile of the library or an executable, and [`build_options`] puts
//! the options of a profile before those of the command line.

use std::ffi::OsString;
use std::path::Path;

use super::command_line::{
    CommandKind, GivenOption, HELP_OPTIONS, OptionError, TARGET_OPTIONS, absolute, check,
    match_word,
};
use super::options::OptionClass;
use crate::manifest::configuration::{Executable, Package, Profile};
use crate::manifest::identifiers::{IdentifierError, ProfileName};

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
        let name = given.option().name;
        if TARGET_OPTIONS.contains(&name) || HELP_OPTIONS.contains(&name) {
            return Err(OptionError::ReadByKnapsac(given.dashed()));
        }
        options.push(absolute(given, project_dir));
    }
    Ok(options)
}
