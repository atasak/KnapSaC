use std::ffi::OsStr;

use super::file_access_test::{Outside, assert_outside};
use crate::file_access::FileAccessError;
use crate::file_access::git::*;
use crate::testing::{TestDir, no_output};

#[test]
fn remotes_that_are_not_local_are_refused() {
    let _dir = TestDir::new();
    for url in [
        "https://example.com/package.git",
        "http://example.com/package.git",
        "ssh://git@example.com/package.git",
        "git://example.com/package.git",
        "git@example.com:package.git",
        "example.com:package",
        "file://example.com/tmp/package",
        "",
    ] {
        match check_remote(url) {
            Err(FileAccessError::RemoteNotLocal { url: refused }) => assert_eq!(refused, url),
            other => panic!("{url}: {other:?}"),
        }
    }
}

#[test]
fn local_remotes_must_be_inside_a_test_directory() {
    let dir = TestDir::new();
    let outside = Outside::new();
    let remote = dir.bare_remote("remote", &[]);
    check_remote(remote.to_str().unwrap()).unwrap();
    check_remote(&format!("file://{}", remote.display())).unwrap();
    // A `:` after a `/` is part of a path.
    check_remote(&format!("{}/new:name", dir.path().display())).unwrap();

    let path = outside.join("dir");
    assert_outside(check_remote(path.to_str().unwrap()), &path);
    assert_outside(check_remote(&format!("file://{}", path.display())), &path);
    let via_dot_dot = remote.join("../..").join(outside.path.file_name().unwrap());
    assert_outside(check_remote(via_dot_dot.to_str().unwrap()), &via_dot_dot);
}

#[test]
fn git_leaves_out_the_user_s_configuration() {
    let dir = TestDir::new();
    assert_eq!(repository_root(dir.path(), &no_output()).unwrap(), None);
    let output = run_git(
        git_command()
            .env("GIT_CEILING_DIRECTORIES", dir.path())
            .arg("-C")
            .arg(dir.path())
            .args(["config", "--list", "--show-scope"]),
    )
    .unwrap();
    // Only the settings of KnapSaC's command line are left.
    assert_eq!(
        output,
        "command\tprotocol.allow=never\ncommand\tprotocol.file.allow=always\n"
    );
}

#[test]
fn git_finds_the_repository_root_inside_the_test_directory() {
    let dir = TestDir::new();
    let plain = dir.dir("plain");
    assert_eq!(repository_root(&plain, &no_output()).unwrap(), None);
    let repository = dir.repository(
        "repository",
        &[("src/main.sac", "int main() { return 0; }\n")],
    );
    let sub = repository.join("src");
    assert_eq!(
        repository_root(&sub, &no_output()).unwrap(),
        Some(repository.clone())
    );
    assert_eq!(
        repository_root(&repository, &no_output()).unwrap(),
        Some(repository)
    );
}

#[test]
fn a_failed_git_command_is_an_error_with_its_output() {
    let dir = TestDir::new();
    let result = run_git(
        git_command()
            .arg("--git-dir")
            .arg(dir.join("missing"))
            .args(["rev-parse", "HEAD"]),
    );
    let error = result.unwrap_err();
    let message = error.to_string();
    assert!(!message.contains('\n'), "{message}");
    match &error {
        FileAccessError::GitFailed { stderr, .. } => {
            assert!(!stderr.is_empty());
            assert!(
                !message.contains(stderr.lines().next().unwrap()),
                "{message}"
            );
            assert_eq!(error.details(), stderr.lines().collect::<Vec<_>>());
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn git_does_not_get_the_variables_that_name_a_repository() {
    let command = git_command();
    let envs: Vec<_> = command.get_envs().collect();
    for variable in ["GIT_DIR", "GIT_WORK_TREE"] {
        assert!(
            envs.contains(&(OsStr::new(variable), None)),
            "{variable}: {envs:?}"
        );
    }
}
