//! Tests of `knapsac clean` (see `doc/design/command-line-interface.md`).
//! The command itself is tested in the library, in `commands::clean`.

use std::path::Path;
use std::process::{Command, Output};

use knapsac::file_access::{self, WARNING};
use knapsac::testing::TestDir;

/// Runs `knapsac clean` in `current_dir`, without `KNAPSAC_HOME`, so that
/// the cache is `cache` in the test directory.
fn knapsac(dir: &TestDir, current_dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_knapsac"))
        .arg("clean")
        .current_dir(current_dir)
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

#[test]
fn clean_empties_target_keeps_build_lock_and_leaves_the_cache() {
    let dir = TestDir::new();
    dir.file("KnapSaC.toml", "[package]\nname = \"matrix\"\n");
    let src = dir.dir("src");
    let target = dir.dir("target");
    file_access::write(&target.join("build.lock"), "").unwrap();
    file_access::write(&target.join("matrix"), "123").unwrap();
    let work = target.join("x86_64/default/work/1");
    file_access::create_dir_all(&work).unwrap();
    file_access::write(&work.join("Matrix.c"), "45").unwrap();
    let cache = dir.dir("cache");
    file_access::write(&cache.join("version"), "1\n").unwrap();
    file_access::write(&cache.join("cache.lock"), "").unwrap();

    let output = knapsac(&dir, &src);

    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stderr(&output), "Removed 2 files, 5 B\n");
    assert_eq!(output.stdout, b"");
    assert_eq!(
        file_access::read_dir(&target).unwrap(),
        [target.join("build.lock")]
    );
    assert_eq!(
        file_access::read_dir(&cache).unwrap(),
        [cache.join("cache.lock"), cache.join("version")]
    );
    assert_eq!(
        file_access::read_to_string(&cache.join("version")).unwrap(),
        "1\n"
    );
}

#[test]
fn clean_without_target_succeeds_and_creates_nothing() {
    let dir = TestDir::new();
    dir.file("KnapSaC.toml", "[package]\nname = \"matrix\"\n");
    let output = knapsac(&dir, dir.path());
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stderr(&output), "Removed 0 files, 0 B\n");
    assert_eq!(
        file_access::read_dir(dir.path()).unwrap(),
        [dir.join("KnapSaC.toml")]
    );
}
