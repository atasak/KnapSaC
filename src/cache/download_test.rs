use std::path::{Path, PathBuf};

use crate::cache::keys::RepoKey;
use crate::cache::{Cache, CacheError, Entry, Use};
use crate::file_access::{self, git::git_command};
use crate::git::{Git, GitError, run_git};
use crate::git_test::{calls, rev_parse, stand_in};
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::{Commit, PackageName, RefName};
use crate::testing::{TestDir, no_output};

fn url(path: &Path) -> GitUrl {
    GitUrl::new(path.to_str().unwrap()).unwrap()
}

fn tag(name: &str) -> RefName {
    RefName::new(name).unwrap()
}

fn package() -> PackageName {
    PackageName::new("numerics").unwrap()
}

/// Adds a commit with the same files on top of `HEAD` of the bare remote, and
/// moves the tag `name` to it. Returns the new commit.
fn move_tag(remote: &Path, name: &str) -> Commit {
    let git = |arguments: &[&str]| {
        run_git(
            git_command()
                .arg("--git-dir")
                .arg(remote)
                .args([
                    "-c",
                    "user.name=KnapSaC test",
                    "-c",
                    "user.email=test@knapsac.invalid",
                ])
                .args(arguments),
        )
        .unwrap()
    };
    let commit = git(&["commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", "Moved"]);
    let commit = Commit::new(commit.trim_end()).unwrap();
    git(&["update-ref", "refs/heads/main", commit.as_str()]);
    git(&["tag", "--force", "--end-of-options", name, commit.as_str()]);
    commit
}

/// The names in a directory, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = file_access::read_dir(dir)
        .unwrap()
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Checks that the cache holds no entry for `commit`, and nothing in `tmp/`
/// for it.
fn assert_nothing_left(cache: &Cache, remote: &Path, commit: &Commit) {
    let entry = Entry::source(&RepoKey::new(&url(remote)), commit);
    let tmp = cache.tmp_paths(&entry);
    for path in [cache.entry_path(&entry), tmp.entry, tmp.git, tmp.cwd] {
        assert!(!file_access::exists(&path).unwrap(), "{}", path.display());
    }
    assert!(
        !file_access::exists(&cache.use_path(&entry, Use::Used)).unwrap(),
        "the use file is left"
    );
}

fn open(dir: &TestDir) -> Cache {
    Cache::open(&dir.path().join("cache"), &no_output()).unwrap()
}

#[test]
fn a_tag_is_downloaded_without_git() {
    let dir = TestDir::new();
    let remote = dir.bare_remote(
        "remote",
        &[
            ("KnapSaC.toml", "[package]\n"),
            ("src/fft.sac", "module fft;\n"),
        ],
    );
    dir.tag(&remote, "v1.0.0", false);
    dir.tag(&remote, "v2.0.0", true);
    let head = rev_parse(&remote, "HEAD");
    let output = no_output();
    let git = Git::new(&output);
    let cache = open(&dir);
    for name in ["v1.0.0", "v2.0.0"] {
        let path = cache
            .download_tag(&git, &url(&remote), &tag(name), &head, &package(), &output)
            .unwrap();
        let entry = Entry::source(&RepoKey::new(&url(&remote)), &head);
        assert_eq!(path, cache.entry_path(&entry));
        assert_eq!(names(&path), ["KnapSaC.toml", "src"]);
        assert_eq!(
            file_access::read_to_string(&path.join("src/fft.sac")).unwrap(),
            "module fft;\n"
        );
        assert!(file_access::exists(&cache.use_path(&entry, Use::Used)).unwrap());
        let tmp = cache.tmp_paths(&entry);
        for leftover in [tmp.entry, tmp.git, tmp.cwd] {
            assert!(!file_access::exists(&leftover).unwrap());
        }
    }
}

#[test]
fn an_entry_in_the_cache_is_used_without_the_remote() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[("README", "A package\n")]);
    dir.tag(&remote, "v1.0.0", false);
    let head = rev_parse(&remote, "HEAD");
    let output = no_output();
    let cache = open(&dir);
    let first = cache
        .download_tag(
            &Git::new(&output),
            &url(&remote),
            &tag("v1.0.0"),
            &head,
            &package(),
            &output,
        )
        .unwrap();

    file_access::remove_dir_all(&remote).unwrap();
    let (program, log) = stand_in(&dir, "git", "git version 2.56.1");
    let git = Git::new(&output).with_program(&program);
    let again = cache
        .download_tag(
            &git,
            &url(&remote),
            &tag("v1.0.0"),
            &head,
            &package(),
            &output,
        )
        .unwrap();
    assert_eq!(again, first);
    let again = cache
        .download_commit(&git, &url(&remote), &head, &output)
        .unwrap();
    assert_eq!(again, first);
    assert_eq!(calls(&log), Vec::<String>::new());
}

#[test]
fn a_missing_tag_is_an_error_and_leaves_nothing() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[("README", "A package\n")]);
    dir.tag(&remote, "v1.0.0", false);
    let head = rev_parse(&remote, "HEAD");
    let output = no_output();
    let git = Git::new(&output);
    let cache = open(&dir);
    let result = cache.download_tag(
        &git,
        &url(&remote),
        &tag("v1.1.0"),
        &head,
        &package(),
        &output,
    );
    match result {
        Err(error @ CacheError::MissingTag { .. }) => assert_eq!(
            error.to_string(),
            format!(
                "the tag `v1.1.0` of {}, at {head}, no longer exists; `knapsac update numerics` chooses another version",
                remote.display()
            )
        ),
        other => panic!("{other:?}"),
    }
    assert_nothing_left(&cache, &remote, &head);
}

/// Whether anyone may write `path`, without following a symbolic link.
fn writable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    file_access::symlink_metadata(path)
        .unwrap()
        .permissions()
        .mode()
        & 0o222
        != 0
}

#[test]
fn a_downloaded_source_entry_is_read_only() {
    let dir = TestDir::new();
    let remote = dir.bare_remote(
        "remote",
        &[
            ("KnapSaC.toml", "[package]\n"),
            ("src/fft.sac", "module fft;\n"),
        ],
    );
    dir.tag(&remote, "v1.0.0", false);
    let head = rev_parse(&remote, "HEAD");
    let output = no_output();
    let cache = open(&dir);
    let path = cache
        .download_tag(
            &Git::new(&output),
            &url(&remote),
            &tag("v1.0.0"),
            &head,
            &package(),
            &output,
        )
        .unwrap();
    for relative in ["", "KnapSaC.toml", "src", "src/fft.sac"] {
        assert!(!writable(&path.join(relative)), "{relative}");
    }
}

#[test]
fn a_failed_download_after_a_read_only_leftover_leaves_nothing_in_tmp() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[("README", "A package\n")]);
    dir.tag(&remote, "v1.0.0", false);
    let head = rev_parse(&remote, "HEAD");
    let output = no_output();
    let cache = open(&dir);
    let entry = Entry::source(&RepoKey::new(&url(&remote)), &head);
    // As a process that was interrupted just before the rename leaves it.
    let leftover = cache.tmp_paths(&entry).entry;
    file_access::create_dir_all(&leftover.join("src")).unwrap();
    file_access::write(&leftover.join("src/fft.sac"), "module fft;\n").unwrap();
    file_access::remove_write_permission_inside(&leftover).unwrap();
    let result = cache.download_tag(
        &Git::new(&output),
        &url(&remote),
        &tag("v1.1.0"),
        &head,
        &package(),
        &output,
    );
    assert!(
        matches!(result, Err(CacheError::MissingTag { .. })),
        "{result:?}"
    );
    assert_nothing_left(&cache, &remote, &head);
}

#[test]
fn a_moved_tag_is_an_error_and_leaves_nothing() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[("README", "A package\n")]);
    dir.tag(&remote, "v1.0.0", true);
    let locked = rev_parse(&remote, "HEAD");
    let moved = move_tag(&remote, "v1.0.0");
    assert_ne!(moved, locked);
    let output = no_output();
    let git = Git::new(&output);
    let cache = open(&dir);
    let result = cache.download_tag(
        &git,
        &url(&remote),
        &tag("v1.0.0"),
        &locked,
        &package(),
        &output,
    );
    match result {
        Err(error @ CacheError::MovedTag { .. }) => assert_eq!(
            error.to_string(),
            format!(
                "the tag `v1.0.0` of {} points to {moved} instead of {locked}; `knapsac update numerics` accepts the new commit",
                remote.display()
            )
        ),
        other => panic!("{other:?}"),
    }
    assert_nothing_left(&cache, &remote, &locked);
    assert_nothing_left(&cache, &remote, &moved);
}

#[test]
fn a_failed_fetch_leaves_nothing() {
    let dir = TestDir::new();
    let missing = dir.join("missing");
    let commit = Commit::new(&"1".repeat(40)).unwrap();
    let output = no_output();
    let git = Git::new(&output);
    let cache = open(&dir);
    match cache.download_tag(
        &git,
        &url(&missing),
        &tag("v1.0.0"),
        &commit,
        &package(),
        &output,
    ) {
        Err(CacheError::Git(GitError::Failed { command, .. })) => {
            assert!(command.contains(" fetch "), "{command}");
        }
        other => panic!("{other:?}"),
    }
    assert_nothing_left(&cache, &missing, &commit);
    match cache.download_commit(&git, &url(&missing), &commit, &output) {
        Err(CacheError::Git(GitError::Failed { .. })) => {}
        other => panic!("{other:?}"),
    }
    assert_nothing_left(&cache, &missing, &commit);
}

#[test]
fn a_commit_and_a_branch_are_downloaded() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[("README", "First\n")]);
    let first = rev_parse(&remote, "HEAD");
    // `move_tag` also moves `main` on.
    let second = move_tag(&remote, "later");
    let output = no_output();
    let git = Git::new(&output);
    let cache = open(&dir);

    // A commit that no branch or tag points to any more.
    let path = cache
        .download_commit(&git, &url(&remote), &first, &output)
        .unwrap();
    assert_eq!(names(&path), ["README"]);

    let main = git
        .branch_commit(&url(&remote), &RefName::new("main").unwrap())
        .unwrap();
    assert_eq!(main, second);
    let path = cache
        .download_commit(&git, &url(&remote), &main, &output)
        .unwrap();
    assert_eq!(
        path,
        cache.entry_path(&Entry::source(&RepoKey::new(&url(&remote)), &second))
    );
    assert_eq!(names(&path), ["README"]);
}

#[test]
fn a_commit_that_the_remote_does_not_have_leaves_nothing() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[("README", "A package\n")]);
    let commit = Commit::new(&"1".repeat(40)).unwrap();
    let output = no_output();
    let git = Git::new(&output);
    let cache = open(&dir);
    match cache.download_commit(&git, &url(&remote), &commit, &output) {
        Err(CacheError::Git(GitError::Failed { .. })) => {}
        other => panic!("{other:?}"),
    }
    assert_nothing_left(&cache, &remote, &commit);
}

#[test]
fn urls_and_tags_come_after_end_of_options() {
    let dir = TestDir::new();
    let remote = dir.bare_remote("remote", &[("README", "A package\n")]);
    dir.tag(&remote, "v1.0.0", false);
    let head = rev_parse(&remote, "HEAD");
    let (program, log) = stand_in(&dir, "git", "git version 2.56.1");
    let output = no_output();
    let git = Git::new(&output).with_program(&program);
    let cache = open(&dir);
    cache
        .download_tag(
            &git,
            &url(&remote),
            &tag("v1.0.0"),
            &head,
            &package(),
            &output,
        )
        .unwrap();
    let other = dir.bare_remote("other", &[("README", "Other\n")]);
    let other_head = rev_parse(&other, "HEAD");
    cache
        .download_commit(&git, &url(&other), &other_head, &output)
        .unwrap();
    let calls = calls(&log);
    let fetches: Vec<&String> = calls
        .iter()
        .filter(|call| call.contains(" fetch "))
        .collect();
    assert_eq!(fetches.len(), 2, "{calls:?}");
    assert!(
        fetches[0].ends_with(&format!(
            " fetch --depth 1 --no-tags --quiet --end-of-options {} refs/tags/v1.0.0",
            remote.display()
        )),
        "{calls:?}"
    );
    assert!(
        fetches[1].ends_with(&format!(
            " fetch --depth 1 --no-tags --quiet --end-of-options {} {other_head}",
            other.display()
        )),
        "{calls:?}"
    );
    // No other call names a remote.
    for call in &calls {
        let names_remote = [&remote, &other]
            .iter()
            .any(|remote: &&PathBuf| call.contains(&format!(" {}", remote.display())));
        assert!(!names_remote || call.contains(" fetch "), "{calls:?}");
    }
}
