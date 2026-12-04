use std::ffi::OsString;
use std::path::Path;

use crate::manifest::configuration::{Configuration, Package};
use crate::manifest::identifiers::ProfileName;
use crate::sac2c::Target;
use crate::sac2c::command_line::{
    CommandKind, CommandLine, GivenOption, HelpRequest, OptionError, ProfileChoice, build_options,
    check, check_targets, choose_profile, choose_targets, help, release_warning, split,
};
use crate::sac2c::options::{OptionClass, RELEASE};

const CURRENT_DIR: &str = "/home/me/matrix/src";
const PROJECT_DIR: &str = "/home/me/matrix";

/// KnapSaC's own options that take a value, as in the program.
fn takes_value(name: &str) -> bool {
    matches!(name, "jobs" | "profile" | "color" | "sac2c")
}

fn split_for(command: CommandKind, words: &[&str]) -> Result<CommandLine, OptionError> {
    let words: Vec<OsString> = words.iter().map(OsString::from).collect();
    split(&words, command, &takes_value, Path::new(CURRENT_DIR))
}

fn split_build(words: &[&str]) -> Result<CommandLine, OptionError> {
    split_for(CommandKind::Build, words)
}

/// The words of the options of `sac2c`, as they are passed.
fn words(options: &[GivenOption]) -> Vec<String> {
    options
        .iter()
        .flat_map(GivenOption::words)
        .map(|word| word.into_string().unwrap())
        .collect()
}

fn strings(words: &[OsString]) -> Vec<&str> {
    words.iter().map(|word| word.to_str().unwrap()).collect()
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
fn options_of_both_kinds_may_be_mixed_and_keep_their_order() {
    let line = split_build(&[
        "-t",
        "seq",
        "-O3",
        "--jobs",
        "4",
        "-check",
        "c",
        "-DFAST",
        "--profile",
        "release",
        "--locked",
        "-g",
    ])
    .unwrap();
    assert_eq!(
        strings(&line.knapsac),
        ["--jobs", "4", "--profile", "release", "--locked"]
    );
    assert_eq!(strings(&line.targets), ["seq"]);
    assert_eq!(words(&line.options), ["-O3", "-check", "c", "-DFAST", "-g"]);
    assert_eq!(line.help, None);
}

#[test]
fn a_value_joined_with_equals_is_not_followed_by_another() {
    let line = split_build(&["--jobs=4", "bench", "--locked"]).unwrap();
    assert_eq!(strings(&line.knapsac), ["--jobs=4", "bench", "--locked"]);
}

#[test]
fn options_are_found_by_prefix_as_sac2c_finds_them() {
    let line = split_build(&["-O3", "-O", "2", "-tseq", "-DFOO", "-D", "BAR=1"]).unwrap();
    assert_eq!(strings(&line.targets), ["seq"]);
    assert_eq!(
        words(&line.options),
        ["-O3", "-O", "2", "-DFOO", "-D", "BAR=1"]
    );
    let names: Vec<&str> = line.options.iter().map(|o| o.option().name).collect();
    assert_eq!(names, ["O", "O", "D", "D"]);
    assert_eq!(line.options[0].argument().unwrap(), "3");
    assert_eq!(line.options[1].argument().unwrap(), "2");
}

#[test]
fn an_argument_that_starts_with_a_dash_is_not_taken_from_the_next_word() {
    assert_eq!(
        split_build(&["-O", "-g"]).unwrap_err(),
        OptionError::MissingArgument {
            option: "-O".to_string()
        }
    );
    assert_eq!(
        split_build(&["-O"]).unwrap_err(),
        OptionError::MissingArgument {
            option: "-O".to_string()
        }
    );
    // Joined, the argument may start with a dash.
    let line = split_build(&["-D-x"]).unwrap();
    assert_eq!(line.options[0].argument().unwrap(), "-x");
    // The argument of a fixed option is always the next word.
    let line = split_build(&["-Xc", "-O2", "-g"]).unwrap();
    assert_eq!(words(&line.options), ["-Xc", "-O2", "-g"]);
    assert_eq!(
        split_build(&["-Xc"]).unwrap_err(),
        OptionError::MissingArgument {
            option: "-Xc".to_string()
        }
    );
}

#[test]
fn the_next_word_is_an_argument_also_where_the_command_s_argument_was_meant() {
    // `-o` comes before `-olib` in sac2c's source, as in sac2c.
    let line = split_for(CommandKind::Debug, &["-olib", "dir"]).unwrap();
    assert_eq!(words(&line.options), ["-olib"]);
    assert_eq!(line.options[0].option().name, "o");
    assert_eq!(strings(&line.knapsac), ["dir"]);
    let line = split_for(CommandKind::Run, &["-O", "bench"]).unwrap();
    assert_eq!(words(&line.options), ["-O", "bench"]);
    assert!(line.knapsac.is_empty());
}

#[test]
fn trace_a_is_trace_and_not_target_race() {
    let line = split_build(&["-trace", "a"]).unwrap();
    assert!(line.targets.is_empty());
    assert_eq!(words(&line.options), ["-trace", "a"]);
    assert_eq!(line.options[0].option().name, "trace");
}

#[test]
fn tog_is_tog_and_not_target_og() {
    let line = split_build(&["-tog"]).unwrap();
    assert!(line.targets.is_empty());
    assert_eq!(words(&line.options), ["-tog"]);
}

#[test]
fn t_and_target_choose_targets() {
    let line = split_build(&["-t", "seq", "-target", "mt_pth", "-targetcuda", "-tseq"]).unwrap();
    assert_eq!(strings(&line.targets), ["seq", "mt_pth", "cuda", "seq"]);
    assert!(line.options.is_empty());
    assert_eq!(
        split_build(&["-t"]).unwrap_err(),
        OptionError::MissingArgument {
            option: "-t".to_string()
        }
    );
}

#[test]
fn the_words_after_two_dashes_are_left_as_they_are() {
    let line = split_for(
        CommandKind::Run,
        &["bench", "-O3", "--", "-x", "--jobs", "y"],
    )
    .unwrap();
    assert_eq!(strings(&line.knapsac), ["bench", "--", "-x", "--jobs", "y"]);
    assert_eq!(words(&line.options), ["-O3"]);
}

#[test]
fn h_and_help_without_an_argument_are_knapsac_s_help() {
    for words in [&["-h"][..], &["-help"], &["--help"], &["-O3", "-h", "-g"]] {
        let line = split_build(words).unwrap();
        assert_eq!(line.help, Some(HelpRequest::Knapsac), "{words:?}");
    }
}

#[test]
fn h_with_an_argument_is_a_page_of_sac2c_s_help() {
    for words in [
        &["-h", "opt"][..],
        &["-hopt"],
        &["-help", "opt"],
        &["-helpopt"],
    ] {
        let line = split_build(words).unwrap();
        assert_eq!(
            line.help,
            Some(HelpRequest::Page(OsString::from("opt"))),
            "{words:?}"
        );
    }
    // In `knapsac run -h bench`, `bench` is a page, not the executable.
    let line = split_for(CommandKind::Run, &["-h", "bench"]).unwrap();
    assert_eq!(line.help, Some(HelpRequest::Page(OsString::from("bench"))));
    assert!(line.knapsac.is_empty());
}

#[test]
fn after_the_help_only_knapsac_s_own_options_are_read() {
    let line = split_build(&[
        "-g",
        "-h",
        "-nonsense",
        "x",
        "--sac2c",
        "s",
        "-hopt",
        "--",
        "y",
    ])
    .unwrap();
    assert_eq!(line.help, Some(HelpRequest::Knapsac));
    assert_eq!(strings(&line.knapsac), ["--sac2c", "s"]);
    assert_eq!(words(&line.options), ["-g"]);
    let line = split_build(&["-h", "opt", "--help"]).unwrap();
    assert_eq!(line.help, Some(HelpRequest::Page(OsString::from("opt"))));
}

#[test]
fn an_unknown_option_is_an_error_with_the_release_and_the_help() {
    let error = split_build(&["-O3", "-fast"]).unwrap_err();
    assert_eq!(error.to_string(), "unknown option of sac2c: -fast");
    assert_eq!(
        error.details(),
        [format!(
            "KnapSaC knows the options of sac2c {RELEASE}. See `knapsac build -h`."
        )]
    );
    let error = split_for(CommandKind::Run, &["-"]).unwrap_err();
    assert_eq!(error.to_string(), "unknown option of sac2c: -");
    assert_eq!(
        error.details(),
        [format!(
            "KnapSaC knows the options of sac2c {RELEASE}. See `knapsac run -h`."
        )]
    );
}

#[test]
fn a_flag_must_match_exactly() {
    let error = split_build(&["-gx"]).unwrap_err();
    assert!(matches!(error, OptionError::Unknown { .. }), "{error:?}");
}

#[test]
fn a_character_that_is_not_a_flag_is_an_error_with_the_flags() {
    let error = split_build(&["-check", "x"]).unwrap_err();
    assert_eq!(error.to_string(), "-check x: x is not a flag of -check");
    assert_eq!(
        error.details(),
        ["The flags of -check are a, c, p, g, b, t, m, e, h and d."]
    );
    let error = split_build(&["-checkcbz"]).unwrap_err();
    assert_eq!(error.to_string(), "-checkcbz: z is not a flag of -check");
    assert!(split_build(&["-check", "cb", "-checka"]).is_ok());
}

#[test]
fn a_choice_is_one_of_the_list_without_case() {
    let error = split_build(&["-mt_bind", "best"]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "-mt_bind best: best is not a choice of -mt_bind"
    );
    assert_eq!(
        error.details(),
        ["The choices of -mt_bind are off, simple, env, numa, socket and env_pus_string."]
    );
    // `ARG_CHOICE` compares without case.
    let line = split_build(&["-mt_bind", "Simple"]).unwrap();
    assert_eq!(words(&line.options), ["-mt_bind", "Simple"]);
}

#[test]
fn numbers_are_left_to_sac2c() {
    let line = split_build(&["-Ofast", "-maxoptcyc", "many"]).unwrap();
    assert_eq!(words(&line.options), ["-Ofast", "-maxoptcyc", "many"]);
}

/// The option's class, as the error of `check` gives it.
fn refused(command: CommandKind, debug: bool, words: &[&str]) -> Option<OptionError> {
    let line = split_for(command, words).unwrap();
    check(&line.options, command, debug).err()
}

#[test]
fn each_refused_class_has_its_own_message() {
    let cases: [(&str, OptionClass, &str, &[&str]); 6] = [
        (
            "-o",
            OptionClass::ControlledByKnapsac,
            "-o is controlled by KnapSaC, so knapsac build does not accept it",
            &["To debug sac2c, use `knapsac debug <unit> -o …`."],
        ),
        (
            "-b",
            OptionClass::StopsBuild,
            "-b stops the build, so knapsac build does not accept it",
            &["To debug sac2c, use `knapsac debug <unit> -b …`."],
        ),
        (
            "-runtime",
            OptionClass::Internal,
            "-runtime is internal to sac2c, so knapsac build does not accept it",
            &["To debug sac2c, use `knapsac debug <unit> -runtime …`."],
        ),
        (
            "-d",
            OptionClass::Debug,
            "-d exists only in a debug build of sac2c, so knapsac build accepts it only with --debug",
            &["To debug sac2c, use `knapsac debug <unit> -d …`."],
        ),
        (
            "-install",
            OptionClass::Never,
            "-install writes into sac2c's installation, so KnapSaC never passes it",
            &[],
        ),
        (
            "-I",
            OptionClass::NoEffect,
            "-I has no effect in sac2c",
            &["For the preprocessor's include path, use -cppI."],
        ),
    ];
    for (option, class, message, details) in cases {
        let words: &[&str] = match option {
            "-o" => &["-o", "out"],
            "-b" => &["-b", "3"],
            "-d" => &["-d", "nocleanup"],
            "-I" => &["-I", "include"],
            _ => &[option],
        };
        let error = refused(CommandKind::Build, false, words).unwrap();
        assert_eq!(
            error,
            OptionError::Refused {
                option: option.to_string(),
                class,
                command: CommandKind::Build
            }
        );
        assert_eq!(error.to_string(), message);
        assert_eq!(error.details(), details);
    }
    let error = refused(CommandKind::Run, false, &["-c"]).unwrap();
    assert_eq!(
        error.to_string(),
        "-c stops the build, so knapsac run does not accept it"
    );
}

#[test]
fn install_and_i_are_refused_by_every_command() {
    for command in [CommandKind::Build, CommandKind::Run, CommandKind::Debug] {
        for debug in [false, true] {
            let error = refused(command, debug, &["-install"]).unwrap();
            assert_eq!(
                error.to_string(),
                "-install writes into sac2c's installation, so KnapSaC never passes it"
            );
            let error = refused(command, debug, &["-I", "x"]).unwrap();
            assert_eq!(error.to_string(), "-I has no effect in sac2c");
        }
    }
}

#[test]
fn debug_allows_d_and_hash() {
    let words = ["-d", "nocleanup", "-#", "d,x"];
    for command in [CommandKind::Build, CommandKind::Run] {
        assert!(refused(command, false, &words).is_some());
        assert_eq!(refused(command, true, &words), None);
    }
    assert_eq!(refused(CommandKind::Debug, false, &words), None);
}

#[test]
fn knapsac_debug_allows_every_class_but_never_and_no_effect() {
    let words = [
        "-o",
        "out",
        "-b",
        "3",
        "-runtime",
        "-V",
        "-noprelude",
        "-v3",
        "-O3",
    ];
    assert_eq!(refused(CommandKind::Debug, false, &words), None);
}

#[test]
fn output_only_options_are_allowed() {
    for command in [CommandKind::Build, CommandKind::Run] {
        assert_eq!(refused(command, false, &["-v3", "-printstart", "1"]), None);
    }
}

#[test]
fn relative_paths_are_resolved_against_the_current_directory() {
    let line = split_build(&[
        "-E",
        "lib",
        "-cppIinclude",
        "-E/opt/lib",
        "-Xc",
        "-Irelative",
    ])
    .unwrap();
    assert_eq!(
        words(&line.options),
        [
            "-E",
            "/home/me/matrix/src/lib",
            "-cppI/home/me/matrix/src/include",
            "-E/opt/lib",
            "-Xc",
            "-Irelative",
        ]
    );
}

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

#[test]
fn another_release_gives_a_warning() {
    assert_eq!(
        release_warning("sac2c 2.2.0-Next-3-gabc\nbuild-type: RELEASE\n").unwrap(),
        format!("sac2c 2.2.0 is installed, but this KnapSaC knows the options of sac2c {RELEASE}")
    );
    assert_eq!(
        release_warning("sac2c v1.3.3-MijasCosta\n").unwrap(),
        format!("sac2c 1.3.3 is installed, but this KnapSaC knows the options of sac2c {RELEASE}")
    );
}

#[test]
fn a_development_build_of_the_same_release_gives_no_warning() {
    for version in [
        format!("sac2c {RELEASE}\n"),
        format!("sac2c {RELEASE}-PuurGeluk\nbuild-type: RELEASE\n"),
        format!("sac2c_d {RELEASE}-PuurGeluk-327-g0665\nbuild-type: DEBUG\n"),
    ] {
        assert_eq!(release_warning(&version), None, "{version}");
    }
}

#[test]
fn the_help_lists_the_options_of_sac2c_by_class() {
    let text = help(CommandKind::Build);
    assert!(text.contains("-t <name>, -target <name>"), "{text}");
    assert!(text.contains("It can be given several times."), "{text}");
    assert!(
        text.contains(&format!("Options of sac2c {RELEASE}")),
        "{text}"
    );
    assert!(text.contains("`knapsac build -h <page>`"), "{text}");
    let after = |heading: &str| -> String {
        let start = text
            .find(&format!("\n{heading}:\n"))
            .unwrap_or_else(|| panic!("{heading}: {text}"));
        let rest = &text[start + heading.len() + 3..];
        rest[..rest.find("\n\n").unwrap_or(rest.len())].to_string()
    };
    let allowed = after("Allowed");
    for option in ["-O", "-check", "-trace", "-tog", "-cppI", "-Xc"] {
        assert!(
            allowed.split_whitespace().any(|w| w == option),
            "{option}: {allowed}"
        );
    }
    for option in ["-t", "-target", "-h", "-help"] {
        assert!(
            !allowed.split_whitespace().any(|w| w == option),
            "{option}: {allowed}"
        );
    }
    assert!(after("Never").split_whitespace().eq(["-install"]));
    assert!(
        after("Debug, only with --debug")
            .split_whitespace()
            .eq(["-d", "-#"])
    );
    for line in text.lines() {
        assert!(line.len() <= 80, "{line}");
    }
    let text = help(CommandKind::Run);
    assert!(!text.contains("several times"), "{text}");
    assert!(help(CommandKind::Debug).contains("Debug, only in a debug build of sac2c"));
}

#[test]
fn an_absolute_path_and_an_empty_one_are_kept() {
    let line = split_build(&["-E", "/opt/lib", "-E", ""]).unwrap();
    assert_eq!(line.options[0].argument().unwrap(), "/opt/lib");
    assert_eq!(line.options[1].argument().unwrap(), "");
}

/// The names of `targets`.
fn names(targets: &[Target]) -> Vec<&str> {
    targets.iter().map(Target::as_str).collect()
}

#[test]
fn build_takes_several_targets_in_their_order_each_once() {
    let line = split_build(&["-t", "seq", "-target", "mt_pth", "-tcuda", "-t", "seq"]).unwrap();
    let targets = check_targets(&line.targets, CommandKind::Build).unwrap();
    assert_eq!(names(&targets), ["seq", "mt_pth", "cuda"]);
    assert!(check_targets(&[], CommandKind::Build).unwrap().is_empty());
}

#[test]
fn run_and_debug_take_one_target() {
    for command in [CommandKind::Run, CommandKind::Debug] {
        let line = split_for(command, &["-t", "seq", "-t", "mt_pth"]).unwrap();
        let error = check_targets(&line.targets, command).unwrap_err();
        assert_eq!(error, OptionError::SeveralTargets { command, count: 2 });
        assert_eq!(
            error.to_string(),
            format!(
                "knapsac {} takes one target, but -t is given 2 times",
                command.name()
            )
        );
        assert_eq!(
            error.details(),
            ["To build several targets at once, use `knapsac build`."]
        );
        let line = split_for(command, &["-t", "seq", "-t", "seq"]).unwrap();
        assert_eq!(
            names(&check_targets(&line.targets, command).unwrap()),
            ["seq"]
        );
    }
}

#[test]
fn an_invalid_target_name_on_the_command_line_is_refused() {
    let long = "a".repeat(65);
    for name in ["../x", "a/b", long.as_str(), "mt-pth"] {
        let line = split_build(&["-t", "seq", "-t", name]).unwrap();
        let error = check_targets(&line.targets, CommandKind::Build).unwrap_err();
        assert_eq!(
            error,
            OptionError::InvalidTarget(format!(
                "`{name}` is not a valid target: a target's name consists of ASCII letters, digits and `_`, and is at most 64 characters long"
            )),
            "{name}"
        );
        assert!(error.details().is_empty());
    }
    let longest = "a".repeat(64);
    let line = split_build(&["-t", &longest]).unwrap();
    assert!(check_targets(&line.targets, CommandKind::Build).is_ok());
}

#[test]
fn the_command_line_comes_before_the_settings_and_those_before_default_sbi() {
    let seq = Target::new("seq").unwrap();
    let mt_pth = Target::new("mt_pth").unwrap();
    assert_eq!(
        names(&choose_targets(vec![seq.clone()], Some(&mt_pth))),
        ["seq"]
    );
    assert_eq!(
        names(&choose_targets(Vec::new(), Some(&mt_pth))),
        ["mt_pth"]
    );
    assert_eq!(names(&choose_targets(Vec::new(), None)), ["default_sbi"]);
    assert_eq!(Target::default_sbi(), Target::new("default_sbi").unwrap());
}
