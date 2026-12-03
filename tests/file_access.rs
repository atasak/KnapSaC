//! Tests of restricted file access in the program, and of the feature
//! `real-directories` (see `doc/design/file-access.md`).

use std::path::Path;
use std::process::{Command, Output};

use knapsac::file_access::WARNING;
use knapsac::testing::TestDir;

/// Runs the program in `dir`, with `KNAPSAC_TEST_DIR` set to `test_dir`, or
/// removed.
fn knapsac(dir: &TestDir, test_dir: Option<&Path>, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_knapsac"));
    command.args(args).current_dir(dir.path());
    match test_dir {
        Some(test_dir) => command.env("KNAPSAC_TEST_DIR", test_dir),
        None => command.env_remove("KNAPSAC_TEST_DIR"),
    };
    command.output().expect("the program starts")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn every_call_starts_with_the_warning() {
    let dir = TestDir::new();
    for test_dir in [Some(dir.path()), None] {
        for args in [
            &[][..],
            &["--help"],
            &["-h"],
            &["--version"],
            &["--quiet"],
            &["--quiet", "--help"],
            &["no-such-command"],
        ] {
            let output = knapsac(&dir, test_dir, args);
            let stderr = stderr(&output);
            assert!(
                stderr.starts_with(&format!("{WARNING}\n")),
                "{args:?} with {test_dir:?}: {stderr}"
            );
        }
    }
}

#[test]
fn without_knapsac_test_dir_the_program_stops_with_its_error() {
    let dir = TestDir::new();
    let output = knapsac(&dir, None, &["--help"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        stderr(&output),
        format!(
            "{WARNING}\nerror: KNAPSAC_TEST_DIR is not set, and this KnapSaC only works in a test directory; a build for real use needs the feature `real-directories`\n"
        )
    );
}

#[test]
fn a_test_directory_that_is_refused_stops_the_program() {
    let dir = TestDir::new();
    // KnapSaC's repository is outside the temporary directory.
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = knapsac(&dir, Some(repository), &["--help"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let expected = format!(
        "{WARNING}\nerror: `{}` cannot be a test directory\n  it is not inside the system's temporary directory",
        repository.display()
    );
    assert!(
        stderr(&output).starts_with(&expected),
        "{}",
        stderr(&output)
    );

    let output = knapsac(&dir, Some(Path::new("relative")), &["--help"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        format!(
            "{WARNING}\nerror: `relative` cannot be a test directory\n  it is not an absolute path\n"
        )
    );
}

#[test]
fn an_unsafe_tmpdir_stops_the_program() {
    let dir = TestDir::new();
    let home = dir.dir("home");
    for (tmpdir, shown) in [
        (Path::new("/"), "/".to_string()),
        (Path::new("."), ".".to_string()),
        (home.as_path(), home.display().to_string()),
        (dir.path(), dir.path().display().to_string()),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_knapsac"))
            .arg("--help")
            .current_dir(dir.path())
            .env("KNAPSAC_TEST_DIR", dir.path())
            .env("TMPDIR", tmpdir)
            .env("HOME", &home)
            .output()
            .expect("the program starts");
        assert_eq!(output.status.code(), Some(1), "TMPDIR={shown}");
        assert_eq!(
            stderr(&output),
            format!(
                "{WARNING}\nerror: `{}` cannot be a test directory\n  the system's temporary directory `{shown}` is `/`, relative, or the home directory or one of its parents; check `TMPDIR`\n",
                dir.path().display()
            ),
            "TMPDIR={shown}"
        );
    }
}

/// Compiles the guard of `src/real_directories_guard.rs` on its own with
/// `rustc`, with the feature turned on, and returns whether it compiles.
fn guard_compiles(dir: &TestDir, options: &[&str]) -> bool {
    let guard = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/real_directories_guard.rs");
    let output = Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
        ])
        .args(["--cfg", "feature=\"real-directories\""])
        .args(options)
        .arg("--out-dir")
        .arg(dir.path())
        .arg(&guard)
        .output()
        .expect("rustc starts");
    let stderr = String::from_utf8(output.stderr).unwrap();
    if output.status.success() {
        true
    } else {
        assert!(
            stderr.contains("the feature `real-directories` cannot be combined"),
            "{options:?}: {stderr}"
        );
        false
    }
}

#[test]
fn the_feature_does_not_compile_with_tests_or_a_development_build() {
    let dir = TestDir::new();
    assert!(guard_compiles(&dir, &["-C", "debug-assertions=off"]));
    assert!(!guard_compiles(&dir, &["-C", "debug-assertions=on"]));
    assert!(!guard_compiles(
        &dir,
        &["-C", "debug-assertions=off", "--test"]
    ));
    assert!(!guard_compiles(
        &dir,
        &["-C", "debug-assertions=off", "--cfg", "doctest"]
    ));
}
