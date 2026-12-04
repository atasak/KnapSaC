use std::ffi::OsString;
use std::path::Path;

use crate::manifest::configuration::{Configuration, Package};
use crate::manifest::identifiers::ProfileName;
use crate::sac2c::command_line::{CommandKind, CommandLine, GivenOption, OptionError, split};
use crate::sac2c::options::{OptionClass, RELEASE};
use crate::sac2c::profile::{ProfileChoice, build_options, choose_profile};

const CURRENT_DIR: &str = "/home/me/matrix/src";
const PROJECT_DIR: &str = "/home/me/matrix";

/// KnapSaC's own options that take a value, as in the program.
fn takes_value(name: &str) -> bool {
    matches!(name, "jobs" | "profile" | "color" | "sac2c")
}

fn split_build(words: &[&str]) -> Result<CommandLine, OptionError> {
    let words: Vec<OsString> = words.iter().map(OsString::from).collect();
    split(
        &words,
        CommandKind::Build,
        &takes_value,
        Path::new(CURRENT_DIR),
    )
}

/// The words of the options of `sac2c`, as they are passed.
fn words(options: &[GivenOption]) -> Vec<String> {
    options
        .iter()
        .flat_map(GivenOption::words)
        .map(|word| word.into_string().unwrap())
        .collect()
}

fn package(text: &str) -> Package {
    Configuration::parse(text, Path::new("KnapSaC.toml"))
        .unwrap()
        .package
        .unwrap()
}

/// A project with the profile `release` and an executable that uses it.
const PROJECT: &str = r#"
[package]
name = "matrix"

[library]
dirs = "src"

[profile.release]
sac2c = ["-O3", "-cppI", "include", "-maxoptcyc", "20"]

[profile.broken]
sac2c = ["-t", "seq", "-nonsense"]

[[executable]]
name = "bench"
main = "bench/main.sac"
profile = "release"

[[executable]]
name = "tool"
main = "tool/main.sac"
"#;

#[test]
fn a_profile_s_relative_paths_are_resolved_against_the_project_s_directory() {
    let package = package(PROJECT);
    let release = ProfileName::new("release").unwrap();
    let command_line = split_build(&["-cppI", "more", "-g"]).unwrap().options;
    let options = build_options(
        &package,
        Some(&release),
        Path::new(PROJECT_DIR),
        &command_line,
        CommandKind::Build,
        false,
    )
    .unwrap();
    assert_eq!(
        words(&options),
        [
            "-O3",
            "-cppI",
            "/home/me/matrix/include",
            "-maxoptcyc",
            "20",
            "-cppI",
            "/home/me/matrix/src/more",
            "-g",
        ]
    );
}

#[test]
fn without_a_profile_only_the_command_line_s_options_are_used() {
    let package = package(PROJECT);
    let command_line = split_build(&["-g"]).unwrap().options;
    let options = build_options(
        &package,
        None,
        Path::new(PROJECT_DIR),
        &command_line,
        CommandKind::Build,
        false,
    )
    .unwrap();
    assert_eq!(words(&options), ["-g"]);
}

/// The options of a profile with the given words, for `command`.
fn profile_result(
    sac2c: &str,
    command: CommandKind,
    debug: bool,
) -> Result<Vec<GivenOption>, OptionError> {
    let package = package(&format!(
        "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src\"\n\n[profile.release]\nsac2c = {sac2c}\n"
    ));
    let release = ProfileName::new("release").unwrap();
    build_options(
        &package,
        Some(&release),
        Path::new(PROJECT_DIR),
        &[],
        command,
        debug,
    )
}

fn in_release(error: OptionError) -> OptionError {
    OptionError::Profile {
        profile: ProfileName::new("release").unwrap(),
        error: Box::new(error),
    }
}

#[test]
fn a_profile_with_t_is_an_error() {
    for (sac2c, option) in [
        (r#"["-t", "seq"]"#, "-t"),
        (r#"["-tseq"]"#, "-t"),
        (r#"["-target", "seq"]"#, "-target"),
    ] {
        let error = profile_result(sac2c, CommandKind::Build, false).unwrap_err();
        assert_eq!(
            error,
            in_release(OptionError::ReadByKnapsac(option.to_string())),
            "{sac2c}"
        );
    }
    let error = profile_result(r#"["-t", "seq"]"#, CommandKind::Build, false).unwrap_err();
    assert_eq!(
        error.to_string(),
        "[profile.release] in KnapSaC.toml: -t is read by KnapSaC, not by sac2c, so it cannot be in a profile"
    );
}

#[test]
fn a_profile_is_checked_like_the_command_line() {
    let error = profile_result(r#"["-O3", "-fast"]"#, CommandKind::Build, false).unwrap_err();
    assert_eq!(
        error,
        in_release(OptionError::Unknown {
            word: "-fast".to_string(),
            command: CommandKind::Build
        })
    );
    assert_eq!(
        error.to_string(),
        "[profile.release] in KnapSaC.toml: unknown option of sac2c: -fast"
    );
    assert_eq!(
        error.details(),
        [format!(
            "KnapSaC knows the options of sac2c {RELEASE}. See `knapsac build -h`."
        )]
    );
    let error = profile_result(r#"["-b", "3"]"#, CommandKind::Run, false).unwrap_err();
    assert_eq!(
        error,
        in_release(OptionError::Refused {
            option: "-b".to_string(),
            class: OptionClass::StopsBuild,
            command: CommandKind::Run
        })
    );
    assert!(profile_result(r#"["-d", "nocleanup"]"#, CommandKind::Build, true).is_ok());
    // `knapsac debug` builds what the unit uses as `knapsac build` does,
    // without `--debug`.
    let error = profile_result(r#"["-b", "3"]"#, CommandKind::Debug, false).unwrap_err();
    assert_eq!(
        error,
        in_release(OptionError::Refused {
            option: "-b".to_string(),
            class: OptionClass::StopsBuild,
            command: CommandKind::Build
        })
    );
    let error = profile_result(r#"["-d", "nocleanup"]"#, CommandKind::Debug, true).unwrap_err();
    assert_eq!(
        error,
        in_release(OptionError::DebugInProfile {
            option: "-d".to_string()
        })
    );
    assert_eq!(
        error.to_string(),
        "[profile.release] in KnapSaC.toml: -d exists only in a debug build of sac2c, so knapsac debug does not accept it in a profile: what the unit uses is built as knapsac build builds it, without --debug"
    );
    assert_eq!(
        error.details(),
        ["To pass it only to the call on the unit, use `knapsac debug <unit> -d …`."]
    );
    let error = profile_result(r#"["-O"]"#, CommandKind::Build, false).unwrap_err();
    assert_eq!(
        error,
        in_release(OptionError::MissingArgument {
            option: "-O".to_string()
        })
    );
}

#[test]
fn a_profile_has_only_options_of_sac2c() {
    let error = profile_result(r#"["-O3", "bench"]"#, CommandKind::Build, false).unwrap_err();
    assert_eq!(
        error,
        in_release(OptionError::NotAnOption("bench".to_string()))
    );
    let error = profile_result(r#"["--jobs", "4"]"#, CommandKind::Build, false).unwrap_err();
    assert_eq!(
        error,
        in_release(OptionError::Unknown {
            word: "--jobs".to_string(),
            command: CommandKind::Build
        })
    );
    let error = profile_result(r#"["-h"]"#, CommandKind::Build, false).unwrap_err();
    assert_eq!(
        error,
        in_release(OptionError::ReadByKnapsac("-h".to_string()))
    );
}

#[test]
fn an_unused_profile_is_not_checked() {
    // `broken` has `-t` and an unknown option.
    let package = package(PROJECT);
    let release = ProfileName::new("release").unwrap();
    for profile in [None, Some(&release)] {
        assert!(
            build_options(
                &package,
                profile,
                Path::new(PROJECT_DIR),
                &[],
                CommandKind::Build,
                false
            )
            .is_ok()
        );
    }
    let broken = ProfileName::new("broken").unwrap();
    assert!(
        build_options(
            &package,
            Some(&broken),
            Path::new(PROJECT_DIR),
            &[],
            CommandKind::Build,
            false
        )
        .is_err()
    );
}

#[test]
fn the_profile_is_that_of_profile_else_the_executable_s_else_none() {
    let package = package(PROJECT);
    let bench = &package.executables[0];
    let tool = &package.executables[1];
    let release = ProfileName::new("release").unwrap();
    let broken = ProfileName::new("broken").unwrap();

    // Without `--profile`.
    assert_eq!(choose_profile(&package, None, None).unwrap(), None);
    assert_eq!(
        choose_profile(&package, None, Some(bench)).unwrap(),
        Some(&release)
    );
    assert_eq!(choose_profile(&package, None, Some(tool)).unwrap(), None);

    // `--profile broken` for the library and every executable.
    let given = ProfileChoice::Named(broken.clone());
    for executable in [None, Some(bench), Some(tool)] {
        assert_eq!(
            choose_profile(&package, Some(&given), executable).unwrap(),
            Some(&broken)
        );
    }

    // `--profile default` means none, also for an executable with a profile.
    let given: ProfileChoice = "default".parse().unwrap();
    assert_eq!(given, ProfileChoice::Default);
    for executable in [None, Some(bench), Some(tool)] {
        assert_eq!(
            choose_profile(&package, Some(&given), executable).unwrap(),
            None
        );
    }
}

#[test]
fn profile_with_a_profile_that_the_project_does_not_have_is_an_error() {
    let package = package(PROJECT);
    let fast = ProfileName::new("fast").unwrap();
    let given = ProfileChoice::Named(fast.clone());
    let error = choose_profile(&package, Some(&given), None).unwrap_err();
    assert_eq!(error, OptionError::UnknownProfile(fast));
    assert_eq!(
        error.to_string(),
        "there is no `[profile.fast]` in KnapSaC.toml"
    );
    assert!("Fast".parse::<ProfileChoice>().is_err());
}

#[test]
fn the_profiles_of_dependencies_are_ignored() {
    // The project and a dependency both have `release`; only the project's
    // package is given, so only its profile is used.
    let project = package(PROJECT);
    let dependency = package(
        "[package]\nname = \"fft\"\n\n[library]\ndirs = \"src\"\n\n[profile.release]\nsac2c = [\"-install\"]\n\n[profile.only-here]\nsac2c = [\"-g\"]\n",
    );
    let release = ProfileName::new("release").unwrap();
    let options = build_options(
        &project,
        Some(&release),
        Path::new(PROJECT_DIR),
        &[],
        CommandKind::Build,
        false,
    )
    .unwrap();
    assert_eq!(words(&options)[0], "-O3");
    // A profile that only the dependency has is unknown.
    let only = ProfileName::new("only-here").unwrap();
    assert!(dependency.profiles.contains_key(&only));
    assert_eq!(
        choose_profile(&project, Some(&ProfileChoice::Named(only.clone())), None).unwrap_err(),
        OptionError::UnknownProfile(only)
    );
}
