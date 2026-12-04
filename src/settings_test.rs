use std::ffi::OsStr;
use std::num::{NonZeroU64, NonZeroUsize};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::file_access::FileAccessError;
use crate::sac2c::Sac2cError;
use crate::settings::{Settings, SettingsError, SettingsProblem, default_location, location};
use crate::testing::TestDir;

#[test]
fn a_missing_file_means_the_defaults() {
    let dir = TestDir::new();
    let settings = Settings::read(&dir.join("settings.toml")).unwrap();
    assert_eq!(settings, Settings::default());
    assert_eq!(settings.jobs, None);
    assert_eq!(settings.target, None);
    // So does an empty file.
    let path = dir.file("empty.toml", "");
    assert_eq!(Settings::read(&path).unwrap(), Settings::default());
}

#[test]
fn the_number_of_jobs_is_that_of_the_option_else_of_the_file_else_1() {
    let dir = TestDir::new();
    let path = dir.file("settings.toml", "jobs = 3\n");
    let settings = Settings::read(&path).unwrap();
    assert_eq!(settings.jobs(None).get(), 3);
    assert_eq!(settings.jobs(NonZeroUsize::new(5)).get(), 5);
    let defaults = Settings::read(&dir.join("missing.toml")).unwrap();
    assert_eq!(defaults.jobs(None).get(), 1);
    assert_eq!(defaults.jobs(NonZeroUsize::new(2)).get(), 2);
}

#[test]
fn jobs_and_target_are_read() {
    let dir = TestDir::new();
    let path = dir.file("settings.toml", "jobs = 2\ntarget = \"mt_pth\"\n");
    let settings = Settings::read(&path).unwrap();
    assert_eq!(settings.jobs.map(|jobs| jobs.get()), Some(2));
    assert_eq!(settings.target.unwrap().as_str(), "mt_pth");
}

/// The problem of the error for `text`, after checking its field and line.
fn problem_of(text: &str, field: &str, line: usize) -> SettingsProblem {
    let path = Path::new("/settings.toml");
    match Settings::parse(text, path).unwrap_err() {
        SettingsError::Invalid {
            path: given,
            line: given_line,
            field: given_field,
            problem,
        } => {
            assert_eq!(given, path);
            assert_eq!((given_field.as_str(), given_line), (field, line), "{text}");
            problem
        }
        other => panic!("{text}: {other:?}"),
    }
}

#[test]
fn an_unknown_field_is_an_error() {
    let text = "jobs = 2\ntarget_dir = \"x\"\n";
    let problem = problem_of(text, "target_dir", 2);
    assert!(matches!(problem, SettingsProblem::Unknown), "{problem:?}");
    let error = Settings::parse(text, Path::new("/s.toml")).unwrap_err();
    assert_eq!(error.to_string(), "`/s.toml`, line 2: invalid `target_dir`");
    assert_eq!(
        problem.to_string(),
        "it is not a field of the settings file"
    );
    // A table is a field too.
    let problem = problem_of("[build]\njobs = 2\n", "build", 1);
    assert!(matches!(problem, SettingsProblem::Unknown), "{problem:?}");
}

#[test]
fn a_value_of_the_wrong_type_is_an_error() {
    for (text, field, expected, found) in [
        ("jobs = \"2\"\n", "jobs", "an integer", "a string"),
        ("jobs = 2.0\n", "jobs", "an integer", "a float"),
        ("target = 1\n", "target", "a string", "an integer"),
        ("target = [\"seq\"]\n", "target", "a string", "a list"),
        (
            "index_timeout = \"60\"\n",
            "index_timeout",
            "an integer",
            "a string",
        ),
        (
            "index_connect_timeout = 1.5\n",
            "index_connect_timeout",
            "an integer",
            "a float",
        ),
    ] {
        let problem = problem_of(text, field, 1);
        assert!(
            matches!(
                problem,
                SettingsProblem::WrongType { expected: e, found: f } if e == expected && f == found
            ),
            "{text}: {problem:?}"
        );
    }
}

#[test]
fn jobs_must_be_greater_than_zero() {
    for (text, number) in [("jobs = 0\n", 0), ("jobs = -3\n", -3)] {
        let problem = problem_of(text, "jobs", 1);
        assert!(
            matches!(problem, SettingsProblem::NotPositive(given) if given == number),
            "{text}: {problem:?}"
        );
    }
    assert_eq!(
        SettingsProblem::NotPositive(0).to_string(),
        "it must be a whole number greater than 0, not 0"
    );
}

#[test]
fn the_timeouts_of_the_index_have_defaults() {
    let settings = Settings::default();
    assert_eq!(settings.index_connect_timeout(), Duration::from_secs(10));
    assert_eq!(settings.index_timeout(), Duration::from_secs(60));
}

#[test]
fn the_timeouts_of_the_index_are_read() {
    let dir = TestDir::new();
    let path = dir.file(
        "settings.toml",
        "index_connect_timeout = 3\nindex_timeout = 120\n",
    );
    let settings = Settings::read(&path).unwrap();
    assert_eq!(settings.index_connect_timeout, NonZeroU64::new(3));
    assert_eq!(settings.index_timeout, NonZeroU64::new(120));
    assert_eq!(settings.index_connect_timeout(), Duration::from_secs(3));
    assert_eq!(settings.index_timeout(), Duration::from_secs(120));
    // Only the one that the file gives changes.
    let path = dir.file("timeout.toml", "index_timeout = 5\n");
    let settings = Settings::read(&path).unwrap();
    assert_eq!(settings.index_connect_timeout(), Duration::from_secs(10));
    assert_eq!(settings.index_timeout(), Duration::from_secs(5));
}

#[test]
fn the_timeouts_of_the_index_must_be_greater_than_zero() {
    for field in ["index_connect_timeout", "index_timeout"] {
        for number in [0, -1] {
            let text = format!("{field} = {number}\n");
            let problem = problem_of(&text, field, 1);
            assert!(
                matches!(problem, SettingsProblem::NotPositive(given) if given == number),
                "{text}: {problem:?}"
            );
        }
    }
}

#[test]
fn an_invalid_target_name_is_refused() {
    let long = "a".repeat(65);
    for name in ["../x", "a/b", long.as_str(), "", "mt-pth", "seq "] {
        let text = format!("\njobs = 1\ntarget = \"{name}\"\n");
        let problem = problem_of(&text, "target", 3);
        assert!(
            matches!(&problem, SettingsProblem::Target(error) if matches!(&**error, Sac2cError::InvalidTarget { name: given } if given == name)),
            "{name}: {problem:?}"
        );
        assert_eq!(
            problem.to_string(),
            format!(
                "`{name}` is not a valid target: a target's name consists of ASCII letters, digits and `_`, and is at most 64 characters long"
            )
        );
    }
    // 64 characters are allowed.
    let text = format!("target = \"{}\"\n", "a".repeat(64));
    assert!(Settings::parse(&text, Path::new("/s.toml")).is_ok());
}

#[test]
fn invalid_toml_is_an_error_with_its_line() {
    let error = Settings::parse("jobs = 1\ntarget = \n", Path::new("/s.toml")).unwrap_err();
    assert!(
        matches!(&error, SettingsError::Syntax { line: 2, .. }),
        "{error:?}"
    );
    assert!(
        error
            .to_string()
            .starts_with("`/s.toml`, line 2: this is not valid TOML: "),
        "{error}"
    );
}

#[test]
fn a_file_that_cannot_be_read_is_an_error() {
    let dir = TestDir::new();
    let path = dir.dir("settings.toml");
    let error = Settings::read(&path).unwrap_err();
    assert!(
        matches!(
            &error,
            SettingsError::FileAccess(FileAccessError::Io { .. })
        ),
        "{error:?}"
    );
}

#[test]
fn knapsac_settings_must_be_absolute() {
    let default = Some(PathBuf::from("/default/settings.toml"));
    assert_eq!(
        location(Some(OsStr::new("/elsewhere.toml")), default.clone()).unwrap(),
        Some(PathBuf::from("/elsewhere.toml"))
    );
    assert_eq!(location(None, default.clone()).unwrap(), default);
    assert_eq!(location(None, None).unwrap(), None);
    for relative in ["", "settings.toml", "./settings.toml"] {
        let error = location(Some(OsStr::new(relative)), None).unwrap_err();
        assert!(
            matches!(&error, SettingsError::NotAbsolute { path } if path == Path::new(relative)),
            "{error:?}"
        );
    }
    assert_eq!(
        location(Some(OsStr::new("s.toml")), None)
            .unwrap_err()
            .to_string(),
        "KNAPSAC_SETTINGS is `s.toml`, which is not an absolute path"
    );
}

#[test]
fn the_default_location_follows_the_platform() {
    let home = Some(Path::new("/home/me"));
    if cfg!(target_os = "macos") {
        assert_eq!(
            default_location(Some(OsStr::new("/xdg")), home),
            Some(PathBuf::from(
                "/home/me/Library/Application Support/knapsac/settings.toml"
            ))
        );
    } else {
        assert_eq!(
            default_location(Some(OsStr::new("/xdg")), home),
            Some(PathBuf::from("/xdg/knapsac/settings.toml"))
        );
        for xdg in [None, Some(OsStr::new("relative")), Some(OsStr::new(""))] {
            assert_eq!(
                default_location(xdg, home),
                Some(PathBuf::from("/home/me/.config/knapsac/settings.toml"))
            );
        }
        assert_eq!(
            default_location(Some(OsStr::new("/xdg")), None),
            Some(PathBuf::from("/xdg/knapsac/settings.toml"))
        );
    }
    assert_eq!(default_location(None, None), None);
}
