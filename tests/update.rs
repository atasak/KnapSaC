//! Tests of `knapsac update` (see "`knapsac update`" in
//! `doc/design/versions-and-lock-file.md`). The choice itself is tested in
//! the library, in `resolution::locking`.

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use knapsac::file_access::git::git_command;
use knapsac::file_access::{self, WARNING};
use knapsac::git::run_git;
use knapsac::project::ProjectLock;
use knapsac::testing::{TestDir, no_output};

/// The command `knapsac update` with `args` in the project `matrix`,
/// without `KNAPSAC_HOME`, so that the cache is `cache` in the test
/// directory.
fn knapsac(dir: &TestDir, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_knapsac"));
    command
        .arg("update")
        .args(args)
        .current_dir(dir.join("matrix"))
        .env("KNAPSAC_TEST_DIR", dir.path())
        .env_remove("KNAPSAC_HOME")
        .env_remove("NO_COLOR");
    command
}

fn run(dir: &TestDir, args: &[&str]) -> Output {
    knapsac(dir, args).output().expect("the program starts")
}

/// Standard error without the warning of a build without `real-directories`.
fn stderr(output: &Output) -> String {
    let stderr = String::from_utf8(output.stderr.clone()).unwrap();
    stderr
        .strip_prefix(&format!("{WARNING}\n"))
        .unwrap_or_else(|| panic!("no warning first: {stderr}"))
        .to_string()
}

/// Creates a bare remote for the package `name` that allows fetches with a
/// filter, with one commit.
fn remote(dir: &TestDir, name: &str) -> PathBuf {
    let remote = dir.bare_remote(name, &[]);
    run_git(git_command().arg("--git-dir").arg(&remote).args([
        "config",
        "uploadpack.allowFilter",
        "true",
    ]))
    .unwrap();
    remote
}

/// A `KnapSaC.toml` of the package `name` with a library, whose
/// `[dependencies]` are `dependencies`, one per line.
fn toml(name: &str, dependencies: &[String]) -> String {
    format!(
        "[package]\nname = \"{name}\"\n\n[library]\ndirs = \"src\"\n\n[dependencies]\n{}",
        dependencies
            .iter()
            .map(|line| format!("{line}\n"))
            .collect::<String>()
    )
}

/// Commits the `KnapSaC.toml` of `name` with `dependencies` on top of
/// `remote`, and tags it `v<version>`.
fn release(dir: &TestDir, remote: &Path, name: &str, version: &str, dependencies: &[String]) {
    dir.new_commit(remote, &[("KnapSaC.toml", &toml(name, dependencies))]);
    dir.tag(remote, &format!("v{version}"), false);
}

/// A dependency on `name` from `remote` with the requirement `requirement`.
fn requires(name: &str, remote: &Path, requirement: &str) -> String {
    format!(
        "{name} = {{ git = \"{}\", version = \"{requirement}\" }}",
        remote.display()
    )
}

/// Writes the project `matrix` with `dependencies`, and returns its
/// directory.
fn project(dir: &TestDir, dependencies: &[String]) -> PathBuf {
    let project = dir.join("matrix");
    if !file_access::exists(&project).unwrap() {
        dir.dir("matrix");
    }
    file_access::write(&project.join("KnapSaC.toml"), toml("matrix", dependencies)).unwrap();
    project
}

/// The project's `KnapSaC.lock`.
fn lock_path(dir: &TestDir) -> PathBuf {
    dir.join("matrix").join("KnapSaC.lock")
}

fn lock_text(dir: &TestDir) -> String {
    file_access::read_to_string(&lock_path(dir)).unwrap()
}

/// A project that depends on `blas` and `fft`, each with the version
/// 1.0.0 locked, and then with the new version 1.1.0.
fn locked_project(dir: &TestDir) {
    let (blas, fft) = (remote(dir, "blas"), remote(dir, "fft"));
    release(dir, &blas, "blas", "1.0.0", &[]);
    release(dir, &fft, "fft", "1.0.0", &[]);
    project(
        dir,
        &[requires("blas", &blas, "1"), requires("fft", &fft, "1")],
    );
    let output = run(dir, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stderr(&output), "Adding blas v1.0.0\nAdding fft v1.0.0\n");
    release(dir, &blas, "blas", "1.1.0", &[]);
    release(dir, &fft, "fft", "1.1.0", &[]);
}

#[test]
fn update_and_update_with_a_name_move_to_newer_versions_and_print_the_changes() {
    let dir = TestDir::new();
    locked_project(&dir);

    let output = run(&dir, &["fft"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stderr(&output), "Updating fft v1.0.0 -> v1.1.0\n");
    assert!(output.stdout.is_empty());
    let text = lock_text(&dir);
    assert!(text.contains("tag = \"v1.0.0\""), "{text}");
    assert!(text.contains("tag = \"v1.1.0\""), "{text}");

    let output = run(&dir, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stderr(&output), "Updating blas v1.0.0 -> v1.1.0\n");
    assert!(!lock_text(&dir).contains("tag = \"v1.0.0\""));
}

#[test]
fn dry_run_shows_the_changes_and_writes_nothing() {
    let dir = TestDir::new();
    locked_project(&dir);
    let text = lock_text(&dir);
    let output = run(&dir, &["--dry-run"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stderr(&output),
        "Updating blas v1.0.0 -> v1.1.0\nUpdating fft v1.0.0 -> v1.1.0\n"
    );
    assert_eq!(lock_text(&dir), text);

    // Without a lock file, none is written.
    file_access::remove_file(&lock_path(&dir)).unwrap();
    let output = run(&dir, &["--dry-run"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stderr(&output), "Adding blas v1.1.0\nAdding fft v1.1.0\n");
    assert!(!file_access::exists(&lock_path(&dir)).unwrap());
}

#[test]
fn a_name_that_is_not_in_the_build_is_an_error() {
    let dir = TestDir::new();
    locked_project(&dir);
    let text = lock_text(&dir);
    let output = run(&dir, &["--color", "never", "fft", "fftw"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: fftw is not a package in the build of matrix\n"
    );
    assert_eq!(lock_text(&dir), text);
}

#[test]
fn a_conflict_ends_with_the_command_that_also_changes_the_locked_packages() {
    let dir = TestDir::new();
    let (blas, fft) = (remote(&dir, "blas"), remote(&dir, "fft"));
    release(&dir, &fft, "fft", "0.3.0", &[]);
    release(&dir, &fft, "fft", "0.4.0", &[]);
    release(
        &dir,
        &blas,
        "blas",
        "1.4.0",
        &[requires("fft", &fft, "0.3")],
    );
    release(
        &dir,
        &blas,
        "blas",
        "1.5.0",
        &[requires("fft", &fft, "0.4")],
    );
    project(
        &dir,
        &[requires("blas", &blas, "1"), requires("fft", &fft, "0.4")],
    );
    assert_eq!(run(&dir, &[]).status.code(), Some(0));
    project(
        &dir,
        &[requires("blas", &blas, "1"), requires("fft", &fft, "0.3")],
    );

    let output = run(&dir, &["--color", "never", "fft"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: no version of fft fits all requirements\n  matrix depends on fft ^0.3\n  blas 1.5.0 depends on fft ^0.4\n  So matrix cannot use blas 1.5.0 together with fft ^0.3.\n  To change these too, run `knapsac update blas fft`.\n"
    );
    let output = run(&dir, &["blas", "fft"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        stderr(&output),
        "Updating blas v1.5.0 -> v1.4.0\nUpdating fft v0.4.0 -> v0.3.0\n"
    );
}

#[test]
fn update_creates_target_with_only_build_lock() {
    let dir = TestDir::new();
    let project = project(&dir, &[]);
    let output = run(&dir, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        file_access::read_dir(&project.join("target")).unwrap(),
        [project.join("target/build.lock")]
    );
    assert!(file_access::exists(&project.join("KnapSaC.lock")).unwrap());
}

#[test]
fn update_waits_for_another_process_that_holds_the_project_lock_and_says_so() {
    let dir = TestDir::new();
    let project = project(&dir, &[]);
    let lock = ProjectLock::take(&project, &no_output()).unwrap();
    let mut child = knapsac(&dir, &["--dry-run"])
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    let mut stderr = BufReader::new(child.stderr.take().unwrap());
    let mut lines = Vec::new();
    // It says that it waits, and waits while the lock is held.
    while !lines
        .iter()
        .any(|line: &String| line.starts_with("Waiting"))
    {
        let mut line = String::new();
        assert_ne!(stderr.read_line(&mut line).unwrap(), 0, "{lines:?}");
        lines.push(line);
    }
    assert_eq!(child.try_wait().unwrap(), None);
    drop(lock);
    let mut rest = String::new();
    stderr.read_to_string(&mut rest).unwrap();
    assert!(child.wait().unwrap().success(), "{lines:?} {rest}");
    assert_eq!(
        lines,
        [
            format!("{WARNING}\n"),
            "Waiting for another KnapSaC process that uses this project\n".to_string()
        ]
    );
}

/// Runs `knapsac update --color never` with `KNAPSAC_INDEX` set to
/// `index`, or without it.
fn run_with_index(dir: &TestDir, index: Option<&str>) -> Output {
    let mut command = knapsac(dir, &["--color", "never"]);
    match index {
        Some(index) => command.env("KNAPSAC_INDEX", index),
        None => command.env_remove("KNAPSAC_INDEX"),
    };
    command.output().expect("the program starts")
}

#[test]
fn the_location_of_the_index_is_only_an_error_for_a_command_that_needs_the_index() {
    let dir = TestDir::new();
    let fft = remote(&dir, "fft");
    release(&dir, &fft, "fft", "1.0.0", &[]);
    project(&dir, &[requires("fft", &fft, "1")]);
    let url = "https://www.sac-home.org/knapsac/index.toml";
    // Without a package from the index, neither a missing `KNAPSAC_INDEX`
    // nor a URL in it is an error.
    for index in [None, Some(url)] {
        let output = run_with_index(&dir, index);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{index:?}: {}",
            stderr(&output)
        );
    }

    // With one, both are.
    project(&dir, &["blas = \"1\"".to_string()]);
    let output = run_with_index(&dir, None);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: KNAPSAC_INDEX is not set; this build only reads a local index, so set it to a file in the test directory, or use a build with the feature `real-directories`\n"
    );
    let output = run_with_index(&dir, Some(url));
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        format!(
            "error: KNAPSAC_INDEX is the URL `{url}`, but this build only reads a local index; set it to a file in the test directory, or use a build with the feature `real-directories`\n"
        )
    );
    // So is a relative path.
    let output = run_with_index(&dir, Some("index.toml"));
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "error: KNAPSAC_INDEX is `index.toml`, which is not an absolute path\n"
    );
    assert!(!lock_text(&dir).contains("blas"));

    // A file in the test directory is read, and gives the package's
    // repository.
    let index = dir.file(
        "index.toml",
        &format!(
            "version = 1\n\n[packages]\nfft = {{ git = \"{}\" }}\n",
            fft.display()
        ),
    );
    let output = run_with_index(&dir, Some(index.to_str().unwrap()));
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        format!(
            "error: package blas is not in the package index ({})\n  matrix depends on blas ^1\n  To use a package from a Git repository, give its URL:\n    blas = {{ git = \"https://…\", version = \"1\" }}\n",
            index.display()
        )
    );
    project(&dir, &["fft = \"1\"".to_string()]);
    let output = run_with_index(&dir, Some(index.to_str().unwrap()));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        lock_text(&dir).contains(&format!(
            "name = \"fft\"\nsource = \"index\"\ngit = \"{}\"\n",
            fft.display()
        )),
        "{}",
        lock_text(&dir)
    );
    // A file that cannot be read is an error of reading it.
    file_access::write(&index, "version = 1\n").unwrap();
    let output = run_with_index(&dir, Some(index.to_str().unwrap()));
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        format!(
            "error: the package index {} is invalid: it has no `[packages]`\n",
            index.display()
        )
    );
    // The copy in the cache is never made for a file.
    assert!(!file_access::exists(&dir.path().join("cache/index")).unwrap());
}
