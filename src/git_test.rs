use std::path::{Path, PathBuf};

use crate::file_access::{self, FileAccessError};
use crate::git::{Git, GitError, Tag, run_git};
use crate::manifest::git_url::{GitUrl, Refusal};
use crate::manifest::identifiers::{Commit, RefName};
use crate::testing::{TestDir, no_output};

/// A stand-in for `git` in `dir`, called `name`: it writes the arguments of
/// each call as a line to its log, answers `--version` with `version`, and
/// runs the real `git` for every other call. Returns the program and its log.
pub(crate) fn stand_in(dir: &TestDir, name: &str, version: &str) -> (PathBuf, PathBuf) {
    let log = dir.join(&format!("{name}.log"));
    let script = format!(
        "#!/bin/sh\n\
         printf '%s\\n' \"$*\" >> '{log}'\n\
         for argument in \"$@\"; do\n\
         \x20 if [ \"$argument\" = --version ]; then\n\
         \x20   printf '%s\\n' '{version}'\n\
         \x20   exit 0\n\
         \x20 fi\n\
         done\n\
         exec git \"$@\"\n",
        log = log.display(),
    );
    (dir.program(name, &script), log)
}

/// The calls in the log of a stand-in, one line each.
pub(crate) fn calls(log: &Path) -> Vec<String> {
    if !file_access::exists(log).unwrap() {
        return Vec::new();
    }
    let text = file_access::read_to_string(log).unwrap();
    text.lines().map(String::from).collect()
}

fn url(path: &Path) -> GitUrl {
    GitUrl::new(path.to_str().unwrap()).unwrap()
}

/// The commit that `revision` names in the repository `git_dir`.
pub(crate) fn rev_parse(git_dir: &Path, revision: &str) -> Commit {
    let output = run_git(
        Git::new(&no_output())
            .command()
            .arg("--git-dir")
            .arg(git_dir)
            .args(["rev-parse", "--verify", "--end-of-options", revision]),
    )
    .unwrap();
    Commit::new(output.trim_end()).unwrap()
}

#[test]
fn git_finds_the_repository_root_inside_the_test_directory() {
    let dir = TestDir::new();
    let output = no_output();
    let git = Git::new(&output);
    let plain = dir.dir("plain");
    assert_eq!(git.repository_root(&plain).unwrap(), None);
    let repository = dir.repository(
        "repository",
        &[("src/main.sac", "int main() { return 0; }\n")],
    );
    let sub = repository.join("src");
    assert_eq!(git.repository_root(&sub).unwrap(), Some(repository.clone()));
    assert_eq!(git.repository_root(&repository).unwrap(), Some(repository));
}

#[test]
fn a_failed_git_command_is_an_error_with_its_output() {
    let dir = TestDir::new();
    let output = no_output();
    let git = Git::new(&output);
    let result = git.run(
        git.command()
            .arg("--git-dir")
            .arg(dir.join("missing"))
            .args(["rev-parse", "HEAD"]),
    );
    let error = result.unwrap_err();
    let message = error.to_string();
    assert!(!message.contains('\n'), "{message}");
    match &error {
        GitError::Failed { stderr, .. } => {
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
fn lightweight_and_annotated_tags_give_their_commits() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[("KnapSaC.toml", "[package]\n")]);
    dir.tag(&remote, "v1.0.0", false);
    dir.tag(&remote, "v2.0.0", true);
    let head = rev_parse(&remote, "HEAD");
    // The annotated tag is a tag object of its own, which points to `HEAD`.
    assert_ne!(rev_parse(&remote, "refs/tags/v2.0.0"), head);

    let output = no_output();
    let tags = Git::new(&output).list_tags(&url(&remote)).unwrap();
    let tag = |name: &str| Tag {
        name: RefName::new(name).unwrap(),
        commit: head.clone(),
    };
    assert_eq!(tags, [tag("v1.0.0"), tag("v2.0.0")]);
}

#[test]
fn a_repository_without_tags_has_none() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[]);
    let output = no_output();
    assert_eq!(Git::new(&output).list_tags(&url(&remote)).unwrap(), []);
}

#[test]
fn a_remote_that_does_not_exist_is_an_error() {
    let dir = TestDir::new();
    let missing = dir.join("missing");
    let output = no_output();
    match Git::new(&output).list_tags(&url(&missing)) {
        Err(GitError::Failed {
            command, stderr, ..
        }) => {
            assert!(command.contains(" ls-remote "), "{command}");
            assert!(!stderr.is_empty());
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_missing_git_is_an_error() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[]);
    let output = no_output();
    let git = Git::new(&output).with_program(dir.join("no-git"));
    match git.list_tags(&url(&remote)) {
        Err(GitError::Missing(error)) => {
            assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        }
        other => panic!("{other:?}"),
    }
    match git.repository_root(dir.path()) {
        Err(GitError::Missing(_)) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_old_git_or_other_output_stops_before_any_other_call() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[]);
    dir.tag(&remote, "v1.0.0", false);
    for (index, version) in [
        "git version 2.23.4",
        "git version 2.20.1",
        "git version 1.99.0",
        "git version 2",
        "git version 2.x",
        "git version two",
        "hub version 2.30.0",
        "",
    ]
    .into_iter()
    .enumerate()
    {
        let (program, log) = stand_in(&dir, &format!("git-{index}"), version);
        let output = no_output();
        let git = Git::new(&output).with_program(&program);
        match git.list_tags(&url(&remote)) {
            Err(error @ GitError::TooOld { .. }) => assert_eq!(
                error.to_string(),
                format!("KnapSaC needs Git 2.24 or newer, but `git --version` gives: {version}"),
            ),
            other => panic!("{version}: {other:?}"),
        }
        let calls = calls(&log);
        assert_eq!(calls.len(), 1, "{version}: {calls:?}");
        assert!(calls[0].ends_with(" --version"), "{version}: {calls:?}");
    }
}

#[test]
fn newer_versions_with_suffixes_are_accepted() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[]);
    dir.tag(&remote, "v1.0.0", false);
    for (index, version) in [
        "git version 2.24.0",
        "git version 2.39.3 (Apple Git-146)",
        "git version 2.45.1.windows.1",
        "git version 3.0.0",
    ]
    .into_iter()
    .enumerate()
    {
        let (program, _) = stand_in(&dir, &format!("git-{index}"), version);
        let output = no_output();
        let git = Git::new(&output).with_program(&program);
        let tags = git.list_tags(&url(&remote));
        assert_eq!(tags.unwrap().len(), 1, "{version}");
    }
}

#[test]
fn git_version_runs_once_per_command() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[]);
    let (program, log) = stand_in(&dir, "git", "git version 2.56.1");
    let output = no_output();
    let git = Git::new(&output).with_program(&program);
    git.list_tags(&url(&remote)).unwrap();
    git.list_tags(&url(&remote)).unwrap();
    assert_eq!(git.repository_root(dir.path()).unwrap(), None);
    let calls = calls(&log);
    assert_eq!(calls.len(), 4, "{calls:?}");
    assert!(calls[0].ends_with(" --version"), "{calls:?}");
    for call in &calls[1..] {
        assert!(!call.contains("--version"), "{calls:?}");
    }

    // Another command checks it again.
    let git = Git::new(&output).with_program(&program);
    git.list_tags(&url(&remote)).unwrap();
    let calls = self::calls(&log);
    assert_eq!(calls.len(), 6, "{calls:?}");
    assert!(calls[4].ends_with(" --version"), "{calls:?}");
}

#[test]
fn refused_urls_give_their_error_without_running_git() {
    let dir = TestDir::new();
    let (program, log) = stand_in(&dir, "git", "git version 2.56.1");
    let output = no_output();
    let git = Git::new(&output).with_program(&program);
    // A URL reaches `git` only as a `GitUrl`, which refuses these forms.
    for (text, reason) in [
        ("-uattack", Refusal::StartsWithDash),
        ("ext::sh -c touch% /tmp/x", Refusal::Transport("ext".into())),
        ("http://example.com/x", Refusal::Scheme("http".into())),
        ("-oProxyCommand=x:path", Refusal::StartsWithDash),
        ("-user@host:path", Refusal::StartsWithDash),
        ("user@-host:path", Refusal::ScpDash),
        ("ho$t:path", Refusal::ScpHost("ho$t".into())),
        ("relative/path", Refusal::RelativePath),
    ] {
        let error = GitUrl::new(text).expect_err(text);
        assert_eq!(error.reason, reason, "{text}");
    }
    // Without the feature, an allowed URL that is not local is refused before
    // `git` runs, and so is a path outside the test directories.
    let https = GitUrl::new("https://example.com/sac/fft.git").unwrap();
    match git.list_tags(&https) {
        Err(GitError::FileAccess(FileAccessError::RemoteNotLocal { url })) => {
            assert_eq!(url, https.as_str());
        }
        other => panic!("{other:?}"),
    }
    let outside = GitUrl::new("/srv/fft").unwrap();
    match git.list_tags(&outside) {
        Err(GitError::FileAccess(FileAccessError::Outside { .. })) => {}
        other => panic!("{other:?}"),
    }
    assert_eq!(calls(&log), Vec::<String>::new());
}

#[test]
fn every_url_comes_after_end_of_options() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[]);
    let (program, log) = stand_in(&dir, "git", "git version 2.56.1");
    let output = no_output();
    let git = Git::new(&output).with_program(&program);
    git.list_tags(&url(&remote)).unwrap();
    let calls = calls(&log);
    assert_eq!(calls.len(), 2, "{calls:?}");
    // Each call that names the remote has `--end-of-options` just before it.
    let remote = remote.display().to_string();
    for call in calls.iter().filter(|call| call.contains(&remote)) {
        assert!(
            call.ends_with(&format!(" --end-of-options {remote}")),
            "{calls:?}"
        );
    }
    assert!(calls[1].contains(" ls-remote --tags "), "{calls:?}");
}

#[test]
fn ls_remote_gets_a_git_dir_that_is_no_repository() {
    let dir = TestDir::new();
    let (program, log) = stand_in(&dir, "git", "git version 2.56.1");
    let remote = dir.bare_remote("remote", &[]);
    let output = no_output();
    let git = Git::new(&output).with_program(&program);
    git.list_tags(&url(&remote)).unwrap();
    let calls = calls(&log);
    assert!(
        calls[1].contains(" --git-dir=/dev/null ls-remote "),
        "{calls:?}"
    );
}

#[test]
fn a_branch_gives_its_commit() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[("README", "A package\n")]);
    let output = no_output();
    let git = Git::new(&output);
    let main = RefName::new("main").unwrap();
    assert_eq!(
        git.branch_commit(&url(&remote), &main).unwrap(),
        rev_parse(&remote, "refs/heads/main")
    );
}

#[test]
fn a_missing_branch_is_an_error() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[]);
    let output = no_output();
    let git = Git::new(&output);
    let branch = RefName::new("dev").unwrap();
    match git.branch_commit(&url(&remote), &branch) {
        Err(error @ GitError::MissingBranch { .. }) => {
            assert_eq!(
                error.to_string(),
                format!("{} has no branch `dev`", remote.display())
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_branch_comes_after_the_url_and_end_of_options() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[]);
    let (program, log) = stand_in(&dir, "git", "git version 2.56.1");
    let output = no_output();
    let git = Git::new(&output).with_program(&program);
    git.branch_commit(&url(&remote), &RefName::new("main").unwrap())
        .unwrap();
    let calls = calls(&log);
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(
        calls[1].ends_with(&format!(
            " --git-dir=/dev/null ls-remote --end-of-options {} refs/heads/main",
            remote.display()
        )),
        "{calls:?}"
    );
}
