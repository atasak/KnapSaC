use std::panic::{UnwindSafe, catch_unwind};
use std::path::Path;

use crate::file_access::git::git_command;
use crate::file_access::{is_test_dir, read_to_string};
use crate::git::{Git, run_git};
use crate::testing::{TestDir, no_output};

/// Runs `f`, which must panic with a message that contains `expected`.
fn assert_panics_with<T>(f: impl FnOnce() -> T + UnwindSafe, expected: &str) {
    let payload = match catch_unwind(f) {
        Ok(_) => panic!("no panic, expected one with `{expected}`"),
        Err(payload) => payload,
    };
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or_default();
    assert!(
        message.contains(expected),
        "the panic `{message}` does not contain `{expected}`"
    );
}

#[test]
fn a_test_dir_is_in_the_set_while_it_exists() {
    let dir = TestDir::new();
    let path = dir.path().to_path_buf();
    assert!(path.is_absolute());
    assert_eq!(path.canonicalize().unwrap(), path);
    assert!(path.starts_with(std::env::temp_dir().canonicalize().unwrap()));
    assert!(is_test_dir(&path));
    drop(dir);
    assert!(!is_test_dir(&path));
    assert!(!path.exists());
}

#[test]
fn each_test_dir_is_new() {
    let first = TestDir::new();
    let second = TestDir::new();
    assert_ne!(first.path(), second.path());
}

#[test]
fn a_name_that_is_not_a_single_name_is_refused() {
    let dir = TestDir::new();
    for name in ["", ".", "..", "a/b", "../a", "/a", "a/", "./a"] {
        assert_panics_with(|| dir.join(name), &format!("`{name}` is not a single name"));
    }
    assert_eq!(dir.join("a"), dir.path().join("a"));
}

#[test]
fn files_and_directories_are_made_inside() {
    let dir = TestDir::new();
    let file = dir.file("file", "contents\n");
    assert_eq!(file, dir.path().join("file"));
    assert_eq!(read_to_string(&file).unwrap(), "contents\n");
    let sub = dir.dir("sub");
    assert!(sub.is_dir());
    assert_panics_with(|| dir.file("file", "again"), "`file` already exists");
}

fn git_output(git_dir: &Path, arguments: &[&str]) -> String {
    run_git(git_command().arg("--git-dir").arg(git_dir).args(arguments)).unwrap()
}

#[test]
fn a_repository_has_one_commit_and_git_finds_its_root() {
    let dir = TestDir::new();
    let repository = dir.repository("repository", &[("a", "A\n"), ("sub/b", "B\n")]);
    assert_eq!(
        Git::new(&no_output()).repository_root(&repository).unwrap(),
        Some(repository.clone())
    );
    let git_dir = repository.join(".git");
    assert_eq!(
        git_output(&git_dir, &["rev-list", "--count", "HEAD"]),
        "1\n"
    );
    assert_eq!(
        git_output(&git_dir, &["symbolic-ref", "HEAD"]),
        "refs/heads/main\n"
    );
    assert_eq!(
        git_output(&git_dir, &["ls-tree", "-r", "--name-only", "HEAD"]),
        "a\nsub/b\n"
    );
    assert_eq!(git_output(&git_dir, &["show", "HEAD:sub/b"]), "B\n");
    // The work tree is clean.
    assert_eq!(
        run_git(
            git_command()
                .arg("--git-dir")
                .arg(&git_dir)
                .arg("--work-tree")
                .arg(&repository)
                .args(["status", "--porcelain"])
        )
        .unwrap(),
        ""
    );
}

#[test]
fn a_bare_remote_has_one_commit_and_git_finds_it() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[("KnapSaC.toml", "[package]\n")]);
    assert_eq!(
        git_output(&remote, &["rev-parse", "--absolute-git-dir"]),
        format!("{}\n", remote.display())
    );
    assert_eq!(
        git_output(&remote, &["rev-parse", "--is-bare-repository"]),
        "true\n"
    );
    assert_eq!(git_output(&remote, &["rev-list", "--count", "main"]), "1\n");
    assert_eq!(
        git_output(&remote, &["show", "main:KnapSaC.toml"]),
        "[package]\n"
    );
    // Only the remote is left in the test directory.
    assert_eq!(
        crate::file_access::read_dir(dir.path()).unwrap(),
        vec![remote.clone()]
    );
    assert!(!remote.join("index").exists());
}

#[test]
fn an_empty_repository_commit_is_allowed() {
    let dir = TestDir::new();
    let repository = dir.repository("empty", &[]);
    assert_eq!(
        git_output(&repository.join(".git"), &["rev-list", "--count", "HEAD"]),
        "1\n"
    );
}

#[test]
fn a_file_path_with_dot_dot_is_refused_in_a_commit() {
    let dir = TestDir::new();
    assert_panics_with(
        || dir.repository("repository", &[("../escape", "x")]),
        "`../escape` is not a relative path",
    );
    // The file would be beside the repository, in the test directory.
    assert!(!dir.path().join("escape").exists());
}
