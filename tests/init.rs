//! Tests of `knapsac init` (see "`knapsac init`" in
//! `doc/design/configuration-file.md`).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use knapsac::file_access::{self, WARNING};
use knapsac::testing::{TestDir, no_output};

/// Runs `knapsac init` in `current_dir`, without a terminal, `NO_COLOR` and
/// `sac2c`.
fn knapsac(dir: &TestDir, current_dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_knapsac"));
    command
        .arg("init")
        .args(args)
        .current_dir(current_dir)
        .env("KNAPSAC_TEST_DIR", dir.path())
        .env_remove("NO_COLOR")
        .env_remove("KNAPSAC_SAC2C");
    command
}

fn run(command: &mut Command) -> Output {
    command.output().expect("the program starts")
}

/// Standard error without the warning of a build without `real-directories`.
fn stderr(output: &Output) -> String {
    let stderr = String::from_utf8(output.stderr.clone()).unwrap();
    stderr
        .strip_prefix(&format!("{WARNING}\n"))
        .unwrap_or_else(|| panic!("no warning first: {stderr}"))
        .to_string()
}

/// The names in a directory, sorted.
fn names(dir: &Path) -> Vec<String> {
    file_access::read_dir(dir)
        .unwrap()
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

fn read(path: &Path) -> String {
    file_access::read_to_string(path).unwrap()
}

/// A directory with a `git` that fails for `init` after it created `.git`,
/// and runs the real `git` otherwise, to put first in `PATH`.
fn failing_git(dir: &TestDir) -> String {
    let search_path = std::env::var_os("PATH").unwrap_or_default();
    let git = file_access::find_program(OsStr::new("git"), &search_path).expect("`git` is found");
    let bin = dir.dir("bin");
    let script = format!(
        "#!/bin/sh\nfor argument; do last=$argument; done\nfor argument; do\n  if [ \"$argument\" = init ]; then\n    mkdir -- \"$last/.git\"\n    echo 'fatal: a failure for the test' >&2\n    exit 1\n  fi\ndone\nexec '{}' \"$@\"\n",
        git.display()
    );
    let program = dir.program("git", &script);
    file_access::rename(&program, &bin.join("git")).unwrap();
    let mut path = bin.into_os_string();
    path.push(":");
    path.push(search_path);
    path.into_string().unwrap()
}

#[test]
fn init_makes_the_current_directory_into_a_project() {
    let dir = TestDir::new();
    let project = dir.dir("matrix");
    let output = run(&mut knapsac(&dir, &project, &[]));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(output.stdout.is_empty());
    assert_eq!(
        stderr(&output),
        format!(
            "Created package matrix (executable) in {}\n",
            project.display()
        )
    );
    assert_eq!(
        names(&project),
        [".git", ".gitignore", "KnapSaC.toml", "src"]
    );
    assert_eq!(
        knapsac::git::Git::new(&no_output())
            .repository_root(&project)
            .unwrap(),
        Some(project.clone())
    );
}

#[test]
fn path_is_relative_to_the_current_directory_and_lib_makes_a_library() {
    let dir = TestDir::new();
    let output = run(&mut knapsac(
        &dir,
        dir.path(),
        &["--path", "a/my-matrix", "--lib", "--no-git", "--quiet"],
    ));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stderr(&output), "");
    let project = dir.join("a").join("my-matrix");
    assert_eq!(names(&project), ["KnapSaC.toml", "src"]);
    assert_eq!(names(&project.join("src")), ["MyMatrix.sac"]);
}

#[test]
fn verbose_shows_the_calls_of_git() {
    let dir = TestDir::new();
    let output = run(&mut knapsac(
        &dir,
        dir.path(),
        &["--path", "matrix", "--verbose", "--color", "never"],
    ));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let stderr = stderr(&output);
    let lines: Vec<&str> = stderr.lines().collect();
    assert_eq!(lines.len(), 4, "{stderr}");
    // The version of `git` is checked once, before its first other call.
    assert!(lines[0].starts_with("Running git "), "{stderr}");
    assert!(lines[0].ends_with(" --version"), "{stderr}");
    // `matrix` does not exist yet, so Git searches from its parent.
    assert!(lines[1].starts_with("Running git "), "{stderr}");
    assert!(
        lines[1].ends_with(&format!(
            " -C {} rev-parse --show-toplevel",
            dir.path().display()
        )),
        "{stderr}"
    );
    assert!(lines[2].starts_with("Running git "), "{stderr}");
    assert!(
        lines[2].ends_with(&format!(
            " init --quiet --end-of-options {}",
            dir.join("matrix").display()
        )),
        "{stderr}"
    );
    assert!(lines[3].starts_with("Created package matrix "), "{stderr}");
}

#[test]
fn git_does_not_use_git_dir_and_git_work_tree_from_the_environment() {
    let dir = TestDir::new();
    let other = dir.repository("other", &[("README", "Another repository\n")]);
    let project = dir.dir("matrix");
    let output = run(knapsac(&dir, &project, &[])
        .env("GIT_DIR", other.join(".git"))
        .env("GIT_WORK_TREE", &other));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    // With the variables, `git` would find `other`, and `init` would not run
    // `git init`.
    assert_eq!(
        names(&project),
        [".git", ".gitignore", "KnapSaC.toml", "src"]
    );
    assert_eq!(
        knapsac::git::Git::new(&no_output())
            .repository_root(&project)
            .unwrap(),
        Some(project.clone())
    );
    assert_eq!(names(&other), [".git", "README"]);
}

#[test]
fn without_a_terminal_a_directory_that_is_not_empty_needs_existing_project() {
    let dir = TestDir::new();
    let project = dir.dir("matrix");
    dir.file("notes.txt", "notes\n");
    file_access::rename(&dir.join("notes.txt"), &project.join("notes.txt")).unwrap();
    let output = run(&mut knapsac(&dir, &project, &[]));
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        format!(
            "error: `{}` is not empty, and there is no terminal to ask whether to add the project to it\n  To add the project to it without asking, use `--existing-project`.\n",
            project.display()
        )
    );
    assert_eq!(names(&project), ["notes.txt"]);

    let output = run(&mut knapsac(&dir, &project, &["--existing-project"]));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        names(&project),
        [".git", ".gitignore", "KnapSaC.toml", "notes.txt", "src"]
    );
}

#[test]
fn an_invalid_name_option_exits_with_2() {
    let dir = TestDir::new();
    for name in ["Matrix", "exec", "", "1x"] {
        let output = run(&mut knapsac(
            &dir,
            dir.path(),
            &["--path", "p", "--name", name],
        ));
        assert_eq!(output.status.code(), Some(2), "{name}");
        let stderr = stderr(&output);
        assert!(
            stderr.starts_with("error: invalid value"),
            "{name}: {stderr}"
        );
        assert!(!file_access::exists(&dir.join("p")).unwrap(), "{name}");
    }
}

#[test]
fn an_invalid_directory_name_suggests_name() {
    let dir = TestDir::new();
    for name in ["exec", "My Project"] {
        let output = run(&mut knapsac(&dir, dir.path(), &["--path", name]));
        assert_eq!(output.status.code(), Some(1), "{name}");
        let stderr = stderr(&output);
        let lines: Vec<&str> = stderr.lines().collect();
        assert_eq!(
            lines[0],
            format!(
                "error: the name of the directory `{}` is not a valid package name",
                dir.join(name).display()
            )
        );
        assert_eq!(
            lines[1],
            "  To give the package another name, use `--name <name>`."
        );
        assert!(!file_access::exists(&dir.join(name)).unwrap(), "{name}");
    }
    let output = run(&mut knapsac(
        &dir,
        dir.path(),
        &["--path", "exec", "--name", "matrix"],
    ));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(read(&dir.join("exec").join("KnapSaC.toml")).contains("name = \"matrix\""));
}

#[test]
fn a_failed_git_init_removes_the_new_directories() {
    let dir = TestDir::new();
    let path = failing_git(&dir);
    let output = run(knapsac(&dir, dir.path(), &["--path", "a/b/matrix"]).env("PATH", path));
    assert_eq!(output.status.code(), Some(1));
    let stderr = stderr(&output);
    assert!(stderr.starts_with("error: `git "), "{stderr}");
    assert!(
        stderr.contains("\n  fatal: a failure for the test\n"),
        "{stderr}"
    );
    assert_eq!(names(dir.path()), ["bin"]);
}

#[test]
fn a_failed_git_init_leaves_what_existed_before() {
    let dir = TestDir::new();
    let path = failing_git(&dir);
    let project: PathBuf = dir.dir("matrix");
    for (name, contents) in [(".gitignore", "*.o\n"), ("notes.txt", "notes\n")] {
        dir.file(name, contents);
        file_access::rename(&dir.join(name), &project.join(name)).unwrap();
    }
    file_access::create_dir(&project.join("src")).unwrap();
    let output = run(knapsac(&dir, &project, &["--existing-project"]).env("PATH", path));
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(names(&project), [".gitignore", "notes.txt", "src"]);
    assert_eq!(read(&project.join(".gitignore")), "*.o\n");
    assert_eq!(read(&project.join("notes.txt")), "notes\n");
    assert!(names(&project.join("src")).is_empty());
}

#[test]
fn the_options_are_in_the_help() {
    let dir = TestDir::new();
    let output = run(&mut knapsac(&dir, dir.path(), &["--help"]));
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    for option in [
        "--path <DIR>",
        "--name <NAME>",
        "--lib",
        "--no-git",
        "--existing-project",
    ] {
        assert!(help.contains(option), "{option}: {help}");
    }
}
