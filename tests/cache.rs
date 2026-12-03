//! Tests of `knapsac cache list` and `knapsac cache clean` (see
//! `doc/design/command-line-interface.md`). The commands themselves are
//! tested in the library, in `commands::cache`.

use std::process::{Command, Output};

use knapsac::cache::Cache;
use knapsac::file_access::{self, WARNING};
use knapsac::testing::{TestDir, no_output};

/// Runs `knapsac cache` with `args`, without `KNAPSAC_HOME`, so that the
/// cache is `cache` in the test directory.
fn knapsac(dir: &TestDir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_knapsac"))
        .arg("cache")
        .args(args)
        .current_dir(dir.path())
        .env("KNAPSAC_TEST_DIR", dir.path())
        .env_remove("KNAPSAC_HOME")
        .env_remove("NO_COLOR")
        .output()
        .expect("the program starts")
}

/// Standard error without the warning of a build without `real-directories`.
fn stderr(output: &Output) -> String {
    let stderr = String::from_utf8(output.stderr.clone()).unwrap();
    stderr
        .strip_prefix(&format!("{WARNING}\n"))
        .unwrap_or_else(|| panic!("no warning first: {stderr}"))
        .to_string()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn list_without_a_cache_says_that_it_is_empty_and_does_not_create_it() {
    let dir = TestDir::new();
    let output = knapsac(&dir, &["list"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stdout(&output), "Total: 0 entries, 0 B\n");
    assert_eq!(
        stderr(&output),
        format!("Cache: {}\n", dir.join("cache").display())
    );
    assert!(!file_access::exists(&dir.join("cache")).unwrap());
}

#[test]
fn list_uses_knapsac_home() {
    let dir = TestDir::new();
    let home = dir.join("home");
    let output = Command::new(env!("CARGO_BIN_EXE_knapsac"))
        .args(["--quiet", "cache", "list"])
        .env("KNAPSAC_TEST_DIR", dir.path())
        .env("KNAPSAC_HOME", &home)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    // `--quiet` leaves out the location.
    assert_eq!(stderr(&output), "");
    assert_eq!(stdout(&output), "Total: 0 entries, 0 B\n");
}

#[test]
fn clean_needs_unused_days_or_all_and_exits_with_2_otherwise() {
    let dir = TestDir::new();
    for args in [
        &["clean"][..],
        &["clean", "--dry-run"],
        &["clean", "--all", "--unused-days", "3"],
        &["clean", "--unused-days", "-1"],
        &["list", "--unused-days", "x"],
    ] {
        let output = knapsac(&dir, args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&output)
        );
        assert!(output.stdout.is_empty(), "{args:?}");
    }
    assert!(!file_access::exists(&dir.join("cache")).unwrap());
}

#[test]
fn clean_all_removes_the_entries() {
    let dir = TestDir::new();
    let root = dir.join("cache");
    drop(Cache::open(&root, &no_output()).unwrap());
    file_access::create_dir_all(&root.join("index")).unwrap();
    file_access::write(&root.join("index/index.toml"), "x").unwrap();

    let output = knapsac(&dir, &["clean", "--all", "--dry-run"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "         -       1 B  index\nTotal: 1 entry, 1 B\n"
    );
    assert!(file_access::exists(&root.join("index")).unwrap());

    let output = knapsac(&dir, &["clean", "--all"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stdout(&output), "");
    assert_eq!(stderr(&output), "Removed 1 entry, 1 B\n");
    assert!(!file_access::exists(&root.join("index")).unwrap());
}

#[test]
fn clean_without_a_cache_succeeds() {
    let dir = TestDir::new();
    let output = knapsac(&dir, &["clean", "--unused-days", "0"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stderr(&output), "Removed 0 entries, 0 B\n");
    assert!(!file_access::exists(&dir.join("cache")).unwrap());
}

#[test]
fn a_directory_that_is_not_a_cache_is_an_error() {
    let dir = TestDir::new();
    let home = dir.dir("home");
    file_access::write(&home.join("notes.txt"), "mine").unwrap();
    for args in [&["list"][..], &["clean", "--all"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_knapsac"))
            .arg("cache")
            .args(args)
            .env("KNAPSAC_TEST_DIR", dir.path())
            .env("KNAPSAC_HOME", &home)
            .env("NO_COLOR", "1")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert_eq!(stdout(&output), "", "{args:?}");
        assert_eq!(
            stderr(&output),
            format!(
                "error: {} is not a KnapSaC cache: it has no file `version` and holds other files; set KNAPSAC_HOME to a new or empty directory\n",
                home.display()
            ),
            "{args:?}"
        );
    }
    assert_eq!(
        file_access::read_dir(&home).unwrap(),
        [home.join("notes.txt")]
    );
}
