use std::ffi::OsStr;
use std::path::Path;

use crate::sac2c::{Sac2cError, Sac2cOrigin, find_sac2c};
use crate::testing::TestDir;

const SCRIPT: &str = "#!/bin/sh\n";

fn os(value: &Path) -> &OsStr {
    value.as_os_str()
}

#[test]
fn the_option_comes_before_the_variable_and_that_before_path() {
    let dir = TestDir::new();
    let option = dir.program("sac2c-option", SCRIPT);
    let variable = dir.program("sac2c-variable", SCRIPT);
    let in_path = dir.program("sac2c", SCRIPT);
    let search_path = os(dir.path());
    let find = |option, variable| find_sac2c(option, variable, search_path, dir.path()).unwrap();
    assert_eq!(find(Some(os(&option)), Some(os(&variable))), option);
    assert_eq!(find(None, Some(os(&variable))), variable);
    assert_eq!(find(None, None), in_path);
}

#[test]
fn an_empty_variable_counts_as_not_set() {
    let dir = TestDir::new();
    let in_path = dir.program("sac2c", SCRIPT);
    let found = find_sac2c(None, Some(OsStr::new("")), os(dir.path()), dir.path()).unwrap();
    assert_eq!(found, in_path);
}

#[test]
fn a_name_without_a_slash_is_looked_up_in_path() {
    let dir = TestDir::new();
    let empty = dir.dir("empty");
    let sac2c_d = dir.program("sac2c_d", SCRIPT);
    let search_path = std::env::join_paths([empty.as_path(), dir.path()]).unwrap();
    for (option, variable) in [(Some("sac2c_d"), None), (None, Some("sac2c_d"))] {
        let found = find_sac2c(
            option.map(OsStr::new),
            variable.map(OsStr::new),
            &search_path,
            dir.path(),
        )
        .unwrap();
        assert_eq!(found, sac2c_d);
    }
}

#[test]
fn a_name_is_also_found_in_a_directory_outside_the_test_directory() {
    let dir = TestDir::new();
    let found = find_sac2c(
        Some(OsStr::new("sh")),
        None,
        OsStr::new("/usr/bin:/bin"),
        dir.path(),
    )
    .unwrap();
    assert!(
        [Path::new("/usr/bin/sh"), Path::new("/bin/sh")].contains(&found.as_path()),
        "{}",
        found.display()
    );
}

#[test]
fn a_relative_path_is_relative_to_the_current_directory() {
    let dir = TestDir::new();
    let sac2c = dir.program("sac2c", SCRIPT);
    let sub = dir.dir("sub");
    for (option, variable) in [(Some("../sac2c"), None), (None, Some("../sac2c"))] {
        let found = find_sac2c(
            option.map(OsStr::new),
            variable.map(OsStr::new),
            OsStr::new(""),
            &sub,
        )
        .unwrap();
        assert_eq!(found, sub.join("../sac2c"));
        assert_eq!(
            crate::file_access::metadata(&found).unwrap().len(),
            crate::file_access::metadata(&sac2c).unwrap().len()
        );
    }
    // From another directory, `../sac2c` is another file, which is missing.
    let other = dir.path().join("x/y");
    crate::file_access::create_dir_all(&other).unwrap();
    let error = find_sac2c(Some(OsStr::new("../sac2c")), None, OsStr::new(""), &other).unwrap_err();
    assert!(matches!(error, Sac2cError::NotFound { .. }), "{error:?}");
}

#[test]
fn a_relative_part_of_path_is_relative_to_the_current_directory() {
    let dir = TestDir::new();
    dir.program("sac2c", SCRIPT);
    let sub = dir.dir("sub");
    let found = find_sac2c(None, None, OsStr::new(".."), &sub).unwrap();
    assert_eq!(found, sub.join("../sac2c"));
}

#[test]
fn without_sac2c_in_path_the_error_says_how_to_give_it() {
    let dir = TestDir::new();
    let error = find_sac2c(None, None, os(dir.path()), dir.path()).unwrap_err();
    assert!(matches!(error, Sac2cError::NotInPath), "{error:?}");
    assert_eq!(error.to_string(), "sac2c not found in PATH");
    assert_eq!(
        error.details(),
        ["Give its location with --sac2c <path> or KNAPSAC_SAC2C."]
    );
}

#[test]
fn a_missing_given_path_is_named_with_its_origin() {
    let dir = TestDir::new();
    let missing = dir.join("sac2c");
    let error = find_sac2c(None, Some(os(&missing)), os(dir.path()), dir.path()).unwrap_err();
    assert!(
        matches!(&error, Sac2cError::NotFound { value, origin: Sac2cOrigin::Variable } if value == os(&missing)),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        format!(
            "sac2c not found: {} (from KNAPSAC_SAC2C)",
            missing.display()
        )
    );
    assert!(error.details().is_empty());
}

#[test]
fn a_given_name_that_is_not_in_path_is_named_with_its_origin() {
    let dir = TestDir::new();
    let error = find_sac2c(
        Some(OsStr::new("sac2c_d")),
        None,
        os(dir.path()),
        dir.path(),
    )
    .unwrap_err();
    assert!(
        matches!(
            &error,
            Sac2cError::NotFound {
                origin: Sac2cOrigin::Option,
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "sac2c not found in PATH: sac2c_d (from --sac2c)"
    );
}

#[test]
fn a_file_that_cannot_be_run_is_not_found() {
    let dir = TestDir::new();
    let file = dir.file("sac2c", SCRIPT);
    let directory = dir.dir("directory");
    for path in [&file, &directory] {
        let error = find_sac2c(Some(os(path)), None, OsStr::new(""), dir.path()).unwrap_err();
        assert!(
            matches!(
                &error,
                Sac2cError::NotFound {
                    origin: Sac2cOrigin::Option,
                    ..
                }
            ),
            "{error:?}"
        );
    }
    // Nor in `PATH`.
    let error = find_sac2c(None, None, os(dir.path()), dir.path()).unwrap_err();
    assert!(matches!(error, Sac2cError::NotInPath), "{error:?}");
}
