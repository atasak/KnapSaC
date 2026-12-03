use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::cache::keys::RepoKey;
use crate::cache::manifest::{Manifest, ManifestFile};
use crate::cache::{Cache, CacheError, Entry, PartKind, Revision, Use};
use crate::file_access::{self, git::git_command};
use crate::git::{Git, GitError, run_git};
use crate::git_test::{calls, rev_parse, stand_in};
use crate::manifest::configuration::PackagePath;
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::{Commit, PackageName, RefName};
use crate::testing::{TestDir, no_output};

pub(super) fn url(path: &Path) -> GitUrl {
    GitUrl::new(path.to_str().unwrap()).unwrap()
}

fn tag(name: &str) -> RefName {
    RefName::new(name).unwrap()
}

fn package() -> PackageName {
    PackageName::new("numerics").unwrap()
}

fn dir_path(path: &str) -> PackagePath {
    PackagePath::new(path).unwrap()
}

fn contents(text: &str) -> ManifestFile {
    ManifestFile::Contents(text.as_bytes().to_vec())
}

fn open(dir: &TestDir) -> Cache {
    Cache::open(&dir.path().join("cache"), &no_output()).unwrap()
}

/// Runs `git` on the bare repository `remote`, as the author of the test's
/// commits.
fn remote_git(remote: &Path, arguments: &[&str]) -> String {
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
}

/// Creates a bare remote that allows fetches with a filter, whose commit
/// `HEAD` holds `files` and the symbolic links `links` (each a path and its
/// target), and tags it `v1.0.0`. Returns the remote and the commit.
pub(super) fn remote(
    dir: &TestDir,
    name: &str,
    files: &[(&str, &str)],
    links: &[(&str, &str)],
) -> (PathBuf, Commit) {
    remote_with_submodules(dir, name, files, links, &[])
}

/// Creates a remote as [`remote`] does, which also has a submodule at each
/// path in `submodules`.
pub(super) fn remote_with_submodules(
    dir: &TestDir,
    name: &str,
    files: &[(&str, &str)],
    links: &[(&str, &str)],
    submodules: &[&str],
) -> (PathBuf, Commit) {
    let remote = dir.bare_remote(name, &[]);
    remote_git(&remote, &["config", "uploadpack.allowFilter", "true"]);
    let commit = add_version(dir, &remote, "v1.0.0", files, links, submodules);
    (remote, commit)
}

/// Commits on top of `HEAD` of the bare `remote` a commit that holds only
/// `files`, the symbolic links `links` (each a path and its target) and a
/// submodule at each path in `submodules`, tags it `tag`, and returns it.
pub(super) fn add_version(
    dir: &TestDir,
    remote: &Path,
    tag: &str,
    files: &[(&str, &str)],
    links: &[(&str, &str)],
    submodules: &[&str],
) -> Commit {
    let name = remote.file_name().unwrap().to_str().unwrap();
    let work_tree = dir.dir(&format!(".{name}.{tag}"));
    for (path, text) in files {
        let path = work_tree.join(path);
        file_access::create_dir_all(path.parent().unwrap()).unwrap();
        file_access::write(&path, text).unwrap();
    }
    for (path, target) in links {
        let path = work_tree.join(path);
        file_access::create_dir_all(path.parent().unwrap()).unwrap();
        symlink(target, &path).unwrap();
    }
    let with_work_tree = |arguments: &[&str]| {
        let mut all = vec!["--work-tree", work_tree.to_str().unwrap()];
        all.extend_from_slice(arguments);
        remote_git(remote, &all)
    };
    with_work_tree(&["add", "--all"]);
    for path in submodules {
        let info = format!("160000,{},{path}", "1".repeat(40));
        with_work_tree(&["update-index", "--add", "--cacheinfo", &info]);
    }
    with_work_tree(&["commit", "--quiet", "--no-verify", "--message", "Files"]);
    file_access::remove_dir_all(&work_tree).unwrap();
    file_access::remove_file(&remote.join("index")).unwrap();
    dir.tag(remote, tag, false);
    rev_parse(remote, "HEAD")
}

/// The files below `dir`, relative to it, sorted.
fn files_below(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(next) = todo.pop() {
        for path in file_access::read_dir(&next).unwrap() {
            if file_access::symlink_metadata(&path).unwrap().is_dir() {
                todo.push(path);
            } else {
                let relative = path.strip_prefix(dir).unwrap();
                found.push(relative.to_string_lossy().into_owned());
            }
        }
    }
    found.sort();
    found
}

fn manifest_entry(cache: &Cache, remote: &Path, commit: &Commit) -> PathBuf {
    cache.entry_path(&Entry::manifest(&RepoKey::new(&url(remote)), commit))
}

/// Checks that the cache holds no manifest entry for `commit`, and nothing
/// in `tmp/` for it.
pub(super) fn assert_nothing_left(cache: &Cache, remote: &Path, commit: &Commit) {
    let entry = Entry::manifest(&RepoKey::new(&url(remote)), commit);
    let tmp = cache.tmp_paths(&entry);
    for path in [cache.entry_path(&entry), tmp.entry, tmp.git, tmp.cwd] {
        assert!(!file_access::exists(&path).unwrap(), "{}", path.display());
    }
}

fn read_tag(
    cache: &Cache,
    git: &Git,
    remote: &Path,
    commit: &Commit,
) -> Result<Manifest, CacheError> {
    let output = no_output();
    cache.manifest_tag(
        git,
        &url(remote),
        &tag("v1.0.0"),
        commit,
        &package(),
        &output,
    )
}

#[test]
fn a_repository_with_one_package() {
    let dir = TestDir::new();
    let toml = "[package]\nname = \"numerics\"\n";
    let (remote, commit) = remote(
        &dir,
        "remote",
        &[("KnapSaC.toml", toml), ("src/fft.sac", "module fft;\n")],
        &[],
    );
    let output = no_output();
    let cache = open(&dir);
    let manifest = read_tag(&cache, &Git::new(&output), &remote, &commit).unwrap();
    assert_eq!(manifest.root(), &contents(toml));
    assert_eq!(manifest.file(&dir_path(".")), Some(&contents(toml)));
    assert_eq!(manifest.file(&dir_path("src")), None);
    let entry = manifest_entry(&cache, &remote, &commit);
    assert_eq!(files_below(&entry), ["KnapSaC.toml"]);
    assert_eq!(
        file_access::read_to_string(&entry.join("KnapSaC.toml")).unwrap(),
        toml
    );
    assert_nothing_left_in_tmp(&cache, &remote, &commit);
    // No source entry is made.
    let source = cache.entry_path(&Entry::source(&RepoKey::new(&url(&remote)), &commit));
    assert!(!file_access::exists(&source).unwrap());
}

fn assert_nothing_left_in_tmp(cache: &Cache, remote: &Path, commit: &Commit) {
    let tmp = cache.tmp_paths(&Entry::manifest(&RepoKey::new(&url(remote)), commit));
    for path in [tmp.entry, tmp.git, tmp.cwd] {
        assert!(!file_access::exists(&path).unwrap(), "{}", path.display());
    }
}

#[test]
fn a_repository_with_several_packages_and_one_missing() {
    let dir = TestDir::new();
    let root = "[package]\nname = \"numerics\"\n\n[[executable]]\nname = \"bench\"\nmain = \"bench.sac\"\n\n[packages]\nfft2d = \"fft2d\"\nblas = \"libs/blas\"\ngone = \"libs/gone\"\n";
    let fft2d = "[package]\nname = \"fft2d\"\n";
    let blas = "[package]\nname = \"blas\"\n";
    let (remote, commit) = remote(
        &dir,
        "remote",
        &[
            ("KnapSaC.toml", root),
            ("fft2d/KnapSaC.toml", fft2d),
            ("fft2d/src/fft2d.sac", "module fft2d;\n"),
            ("libs/blas/KnapSaC.toml", blas),
            ("libs/other/KnapSaC.toml", "[package]\nname = \"other\"\n"),
        ],
        &[],
    );
    let output = no_output();
    let cache = open(&dir);
    let manifest = read_tag(&cache, &Git::new(&output), &remote, &commit).unwrap();
    assert_eq!(manifest.root(), &contents(root));
    assert_eq!(manifest.file(&dir_path("fft2d")), Some(&contents(fft2d)));
    assert_eq!(manifest.file(&dir_path("libs/blas")), Some(&contents(blas)));
    assert_eq!(
        manifest.file(&dir_path("libs/gone")),
        Some(&ManifestFile::Missing)
    );
    assert_eq!(manifest.file(&dir_path("libs/other")), None);
    let entry = manifest_entry(&cache, &remote, &commit);
    assert_eq!(
        files_below(&entry),
        [
            "KnapSaC.toml",
            "fft2d/KnapSaC.toml",
            "libs/blas/KnapSaC.toml"
        ]
    );

    // The entry is read again without contacting the remote.
    file_access::remove_dir_all(&remote).unwrap();
    let (program, log) = stand_in(&dir, "git", "git version 2.56.1");
    let git = Git::new(&output).with_program(&program);
    assert_eq!(read_tag(&cache, &git, &remote, &commit).unwrap(), manifest);
    assert_eq!(
        cache
            .manifest_commit(&git, &url(&remote), &commit, &output)
            .unwrap(),
        manifest
    );
    assert_eq!(calls(&log), Vec::<String>::new());
}

#[test]
fn a_repository_without_a_root_file() {
    let dir = TestDir::new();
    let (remote, commit) = remote(&dir, "remote", &[("README", "Nothing\n")], &[]);
    let output = no_output();
    let cache = open(&dir);
    let manifest = read_tag(&cache, &Git::new(&output), &remote, &commit).unwrap();
    assert_eq!(manifest.root(), &ManifestFile::Missing);
    assert_eq!(
        files_below(&manifest_entry(&cache, &remote, &commit)),
        Vec::<String>::new()
    );
}

#[test]
fn a_root_file_that_is_not_valid_lists_no_packages() {
    let dir = TestDir::new();
    let root = "[packages]\nblas = \"libs/blas\"\nwrong =\n";
    let (remote, commit) = remote(
        &dir,
        "remote",
        &[
            ("KnapSaC.toml", root),
            ("libs/blas/KnapSaC.toml", "[package]\nname = \"blas\"\n"),
        ],
        &[],
    );
    let output = no_output();
    let cache = open(&dir);
    let manifest = read_tag(&cache, &Git::new(&output), &remote, &commit).unwrap();
    assert_eq!(manifest.root(), &contents(root));
    assert_eq!(manifest.file(&dir_path("libs/blas")), None);
}

#[test]
fn a_commit_is_read() {
    let dir = TestDir::new();
    let toml = "[package]\nname = \"numerics\"\n";
    let (remote, commit) = remote(&dir, "remote", &[("KnapSaC.toml", toml)], &[]);
    let output = no_output();
    let cache = open(&dir);
    let manifest = cache
        .manifest_commit(&Git::new(&output), &url(&remote), &commit, &output)
        .unwrap();
    assert_eq!(manifest.root(), &contents(toml));
    assert_eq!(
        files_below(&manifest_entry(&cache, &remote, &commit)),
        ["KnapSaC.toml"]
    );
}

#[test]
fn the_source_entry_is_used_when_it_exists_and_its_use_is_recorded() {
    let dir = TestDir::new();
    let root = "[packages]\nblas = \"libs/blas\"\nfft = \"fft\"\n";
    let blas = "[package]\nname = \"blas\"\n";
    let (remote, commit) = remote(
        &dir,
        "remote",
        &[("KnapSaC.toml", root), ("libs/blas/KnapSaC.toml", blas)],
        &[],
    );
    let output = no_output();
    let cache = open(&dir);
    cache
        .download_tag(
            &Git::new(&output),
            &url(&remote),
            &tag("v1.0.0"),
            &commit,
            &package(),
            &output,
        )
        .unwrap();

    let source = Entry::source(&RepoKey::new(&url(&remote)), &commit);
    let used = cache.use_path(&source, Use::Used);
    set_old(&used);
    let before = file_access::metadata(&used).unwrap().modified().unwrap();

    file_access::remove_dir_all(&remote).unwrap();
    let (program, log) = stand_in(&dir, "git", "git version 2.56.1");
    let git = Git::new(&output).with_program(&program);
    let manifest = read_tag(&cache, &git, &remote, &commit).unwrap();
    assert_eq!(manifest.root(), &contents(root));
    assert_eq!(manifest.file(&dir_path("libs/blas")), Some(&contents(blas)));
    assert_eq!(
        manifest.file(&dir_path("fft")),
        Some(&ManifestFile::Missing)
    );
    assert_eq!(calls(&log), Vec::<String>::new());
    assert!(!file_access::exists(&manifest_entry(&cache, &remote, &commit)).unwrap());
    let after = file_access::metadata(&used).unwrap().modified().unwrap();
    assert!(after > before, "{before:?} {after:?}");
}

/// Sets the time of change of `path` to an hour ago.
pub(super) fn set_old(path: &Path) {
    let hour_ago = SystemTime::now() - Duration::from_secs(3600);
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(hour_ago)
        .unwrap();
}

#[test]
fn a_file_in_the_source_entry_that_cannot_be_read_is_an_error() {
    let dir = TestDir::new();
    let toml = "[package]\nname = \"numerics\"\n";
    let (remote, commit) = remote(&dir, "remote", &[("KnapSaC.toml", toml)], &[]);
    let output = no_output();
    let cache = open(&dir);
    let source = cache
        .download_commit(&Git::new(&output), &url(&remote), &commit, &output)
        .unwrap();
    // A directory where the file was is not a file that cannot be read, so
    // the file is made unreadable instead.
    let file = source.join("KnapSaC.toml");
    std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o000)).unwrap();
    if std::fs::read(&file).is_ok() {
        // Running as root: permissions do not stop reading.
        return;
    }
    match read_tag(&cache, &Git::new(&output), &remote, &commit) {
        Err(CacheError::FileAccess(_)) => {}
        other => panic!("{other:?}"),
    }
    assert_nothing_left(&cache, &remote, &commit);
}

#[test]
fn a_failed_fetch_leaves_no_entry() {
    let dir = TestDir::new();
    let missing = dir.join("missing");
    let commit = Commit::new(&"1".repeat(40)).unwrap();
    let output = no_output();
    let git = Git::new(&output);
    let cache = open(&dir);
    match read_tag(&cache, &git, &missing, &commit) {
        Err(CacheError::Git(GitError::Failed { command, .. })) => {
            assert!(command.contains(" fetch "), "{command}");
        }
        other => panic!("{other:?}"),
    }
    assert_nothing_left(&cache, &missing, &commit);
    match cache.manifest_commit(&git, &url(&missing), &commit, &output) {
        Err(CacheError::Git(GitError::Failed { .. })) => {}
        other => panic!("{other:?}"),
    }
    assert_nothing_left(&cache, &missing, &commit);
}

#[test]
fn a_missing_or_moved_tag_leaves_no_entry() {
    let dir = TestDir::new();
    let (remote, commit) = remote(&dir, "remote", &[("KnapSaC.toml", "[packages]\n")], &[]);
    let output = no_output();
    let git = Git::new(&output);
    let cache = open(&dir);
    match cache.manifest_tag(
        &git,
        &url(&remote),
        &tag("v2.0.0"),
        &commit,
        &package(),
        &output,
    ) {
        Err(CacheError::MissingTag { .. }) => {}
        other => panic!("{other:?}"),
    }
    assert_nothing_left(&cache, &remote, &commit);
    let other = Commit::new(&"1".repeat(40)).unwrap();
    match read_tag(&cache, &git, &remote, &other) {
        Err(CacheError::MovedTag { found, .. }) => assert_eq!(found, commit),
        other => panic!("{other:?}"),
    }
    assert_nothing_left(&cache, &remote, &other);
    assert_nothing_left(&cache, &remote, &commit);
}

#[test]
fn a_file_that_cannot_be_read_after_the_fetch_is_an_error() {
    let dir = TestDir::new();
    let (remote, commit) = remote(
        &dir,
        "remote",
        &[("KnapSaC.toml", "[package]\nname = \"numerics\"\n")],
        &[],
    );
    // Removes the remote before Git reads a file, after the fetch without
    // contents, and then runs the real `git`.
    let script = format!(
        "#!/bin/sh\n\
         for argument in \"$@\"; do\n\
         \x20 if [ \"$argument\" = cat-file ]; then\n\
         \x20   rm -rf '{remote}'\n\
         \x20 fi\n\
         done\n\
         exec git \"$@\"\n",
        remote = remote.display(),
    );
    let program = dir.program("git", &script);
    let output = no_output();
    let git = Git::new(&output).with_program(&program);
    let cache = open(&dir);
    match read_tag(&cache, &git, &remote, &commit) {
        Err(CacheError::Git(GitError::Failed { command, .. })) => {
            assert!(command.contains(" cat-file -p "), "{command}");
        }
        other => panic!("{other:?}"),
    }
    assert!(!file_access::exists(&remote).unwrap());
    assert_nothing_left(&cache, &remote, &commit);
}

/// Reads the manifest of a remote with `files`, `links` and `submodules`,
/// and returns the result with the paths that `git ls-tree` was asked for.
/// Checks that the cache has a manifest entry only if the result is `Ok`.
fn read_with_links(
    files: &[(&str, &str)],
    links: &[(&str, &str)],
    submodules: &[&str],
) -> (Result<Manifest, CacheError>, Vec<String>) {
    let dir = TestDir::new();
    let (remote, commit) = remote_with_submodules(&dir, "remote", files, links, submodules);
    let (program, log) = stand_in(&dir, "stand-in", "git version 2.56.1");
    let output = no_output();
    let git = Git::new(&output).with_program(&program);
    let cache = open(&dir);
    let result = read_tag(&cache, &git, &remote, &commit);
    if result.is_ok() {
        assert_nothing_left_in_tmp(&cache, &remote, &commit);
    } else {
        assert_nothing_left(&cache, &remote, &commit);
    }
    let prefix = format!(" ls-tree --end-of-options {commit} -- ");
    let asked = calls(&log)
        .iter()
        .filter_map(|call| call.split_once(&prefix).map(|(_, path)| path.to_string()))
        .collect();
    (result, asked)
}

/// Checks that `result` is [`CacheError::NotAllowedOnTheWay`] for `part`
/// and `found`, at the tag `v1.0.0`, and returns its message.
fn assert_not_allowed(result: Result<Manifest, CacheError>, part: &str, found: PartKind) -> String {
    match result {
        Err(error @ CacheError::NotAllowedOnTheWay { .. }) => {
            let CacheError::NotAllowedOnTheWay {
                revision,
                part: found_part,
                found: found_kind,
                ..
            } = &error
            else {
                unreachable!()
            };
            assert_eq!(found_part, &dir_path(part));
            assert_eq!(*found_kind, found);
            assert!(
                matches!(revision, Revision::Tag { tag, .. } if tag.as_str() == "v1.0.0"),
                "{revision:?}"
            );
            error.to_string()
        }
        other => panic!("{other:?}"),
    }
}

const BLAS_ROOT: &str = "[packages]\nblas = \"libs/blas\"\n";
const BLAS: &str = "[package]\nname = \"blas\"\n";

#[test]
fn each_part_of_the_path_is_asked_for() {
    let (result, asked) = read_with_links(
        &[
            ("KnapSaC.toml", BLAS_ROOT),
            ("libs/blas/KnapSaC.toml", BLAS),
        ],
        &[],
        &[],
    );
    let manifest = result.unwrap();
    assert_eq!(manifest.file(&dir_path("libs/blas")), Some(&contents(BLAS)));
    assert_eq!(
        asked,
        [
            "KnapSaC.toml",
            "libs",
            "libs/blas",
            "libs/blas/KnapSaC.toml"
        ]
    );
}

#[test]
fn a_symbolic_link_for_the_root_file_is_an_error() {
    let (result, asked) = read_with_links(
        &[("real.toml", BLAS_ROOT)],
        &[("KnapSaC.toml", "real.toml")],
        &[],
    );
    let message = assert_not_allowed(result, "KnapSaC.toml", PartKind::SymbolicLink);
    assert!(message.starts_with("KnapSaC.toml in /"), "{message}");
    assert!(
        message.ends_with(
            " is a symbolic link; KnapSaC does not allow them on the way to a KnapSaC.toml"
        ),
        "{message}"
    );
    assert_eq!(asked, ["KnapSaC.toml"]);
}

#[test]
fn a_symbolic_link_for_a_package_file_is_an_error() {
    let (result, asked) = read_with_links(
        &[("KnapSaC.toml", BLAS_ROOT), ("libs/blas/real.toml", BLAS)],
        &[("libs/blas/KnapSaC.toml", "real.toml")],
        &[],
    );
    assert_not_allowed(result, "libs/blas/KnapSaC.toml", PartKind::SymbolicLink);
    assert_eq!(
        asked,
        [
            "KnapSaC.toml",
            "libs",
            "libs/blas",
            "libs/blas/KnapSaC.toml"
        ]
    );
}

#[test]
fn a_symbolic_link_for_a_package_directory_is_an_error() {
    let (result, asked) = read_with_links(
        &[("KnapSaC.toml", BLAS_ROOT), ("real/KnapSaC.toml", BLAS)],
        &[("libs/blas", "../real")],
        &[],
    );
    assert_not_allowed(result, "libs/blas", PartKind::SymbolicLink);
    assert_eq!(asked, ["KnapSaC.toml", "libs", "libs/blas"]);
}

#[test]
fn a_symbolic_link_for_a_directory_on_the_way_is_an_error() {
    let (result, asked) = read_with_links(
        &[
            ("KnapSaC.toml", BLAS_ROOT),
            ("real/blas/KnapSaC.toml", BLAS),
        ],
        &[("libs", "real")],
        &[],
    );
    let message = assert_not_allowed(result, "libs", PartKind::SymbolicLink);
    assert!(message.starts_with("libs in /"), "{message}");
    assert_eq!(asked, ["KnapSaC.toml", "libs"]);
}

#[test]
fn a_submodule_on_the_way_is_an_error() {
    let (result, _) = read_with_links(&[("KnapSaC.toml", BLAS_ROOT)], &[], &["libs/blas"]);
    let message = assert_not_allowed(result, "libs/blas", PartKind::Submodule);
    assert!(
        message
            .ends_with(" is a submodule; KnapSaC does not allow them on the way to a KnapSaC.toml"),
        "{message}"
    );
    let (result, _) = read_with_links(&[("KnapSaC.toml", BLAS_ROOT)], &[], &["libs"]);
    assert_not_allowed(result, "libs", PartKind::Submodule);
}

#[test]
fn a_file_on_the_way_or_a_directory_at_the_end_is_an_error() {
    let (result, _) = read_with_links(
        &[("KnapSaC.toml", BLAS_ROOT), ("libs", "A file\n")],
        &[],
        &[],
    );
    assert_not_allowed(result, "libs", PartKind::File);
    let (result, _) = read_with_links(
        &[
            ("KnapSaC.toml", BLAS_ROOT),
            ("libs/blas/KnapSaC.toml/inside", "A file\n"),
        ],
        &[],
        &[],
    );
    assert_not_allowed(result, "libs/blas/KnapSaC.toml", PartKind::Directory);
}

/// Downloads the source entry of a remote with `files`, `links` and
/// `submodules`, and then reads the files from it, without the remote.
fn read_source_entry(
    files: &[(&str, &str)],
    links: &[(&str, &str)],
    submodules: &[&str],
) -> Result<Manifest, CacheError> {
    let dir = TestDir::new();
    let (remote, commit) = remote_with_submodules(&dir, "remote", files, links, submodules);
    let output = no_output();
    let cache = open(&dir);
    cache
        .download_tag(
            &Git::new(&output),
            &url(&remote),
            &tag("v1.0.0"),
            &commit,
            &package(),
            &output,
        )
        .unwrap();
    file_access::remove_dir_all(&remote).unwrap();
    let (program, log) = stand_in(&dir, "git", "git version 2.56.1");
    let git = Git::new(&output).with_program(&program);
    let result = read_tag(&cache, &git, &remote, &commit);
    assert_eq!(calls(&log), Vec::<String>::new());
    assert_nothing_left(&cache, &remote, &commit);
    result
}

#[test]
fn a_symbolic_link_in_the_source_entry_is_an_error() {
    let result = read_source_entry(
        &[
            ("KnapSaC.toml", BLAS_ROOT),
            ("real/blas/KnapSaC.toml", BLAS),
        ],
        &[("libs", "real")],
        &[],
    );
    assert_not_allowed(result, "libs", PartKind::SymbolicLink);
    let result = read_source_entry(
        &[("KnapSaC.toml", BLAS_ROOT), ("libs/blas/real.toml", BLAS)],
        &[("libs/blas/KnapSaC.toml", "real.toml")],
        &[],
    );
    assert_not_allowed(result, "libs/blas/KnapSaC.toml", PartKind::SymbolicLink);
}

#[test]
fn a_submodule_in_the_source_entry_is_an_error() {
    let result = read_source_entry(&[("KnapSaC.toml", BLAS_ROOT)], &[], &["libs"]);
    assert_not_allowed(result, "libs", PartKind::Submodule);
    let result = read_source_entry(&[("KnapSaC.toml", BLAS_ROOT)], &[], &["libs/blas"]);
    assert_not_allowed(result, "libs/blas", PartKind::Submodule);
}

#[test]
fn the_fetch_has_no_contents_and_the_url_comes_after_end_of_options() {
    let dir = TestDir::new();
    let (other, other_commit) = remote(&dir, "other", &[("KnapSaC.toml", "[packages]\n")], &[]);
    let (remote, commit) = remote(&dir, "remote", &[("KnapSaC.toml", "[packages]\n")], &[]);
    let (program, log) = stand_in(&dir, "git", "git version 2.56.1");
    let output = no_output();
    let git = Git::new(&output).with_program(&program);
    let cache = open(&dir);
    read_tag(&cache, &git, &remote, &commit).unwrap();
    cache
        .manifest_commit(&git, &url(&other), &other_commit, &output)
        .unwrap();
    let calls = calls(&log);
    let fetches: Vec<&String> = calls
        .iter()
        .filter(|call| call.contains(" fetch "))
        .collect();
    assert_eq!(fetches.len(), 2, "{calls:?}");
    assert!(
        fetches[0].ends_with(
            " fetch --depth 1 --filter=blob:none --no-tags --quiet --end-of-options origin refs/tags/v1.0.0"
        ),
        "{calls:?}"
    );
    assert!(
        fetches[1].ends_with(&format!(
            " fetch --depth 1 --filter=blob:none --no-tags --quiet --end-of-options origin {other_commit}"
        )),
        "{calls:?}"
    );
    for (path, commit) in [(&remote, &commit), (&other, &other_commit)] {
        let path: &Path = path;
        let entry = Entry::manifest(&RepoKey::new(&url(path)), commit);
        let tmp_git = cache.tmp_paths(&entry).git;
        let expected = [
            "config core.repositoryformatversion 1".to_string(),
            "config extensions.partialClone origin".to_string(),
            format!(
                "config --end-of-options remote.origin.url {}",
                path.display()
            ),
            "config remote.origin.promisor true".to_string(),
            "config remote.origin.partialclonefilter blob:none".to_string(),
        ];
        for setting in expected {
            let call = format!("--git-dir={} {setting}", tmp_git.display());
            assert!(
                calls.iter().any(|line| line.ends_with(&call)),
                "{call} in {calls:?}"
            );
        }
    }
    // No other call names a remote.
    for call in &calls {
        let names_remote = [&remote, &other]
            .iter()
            .any(|remote| call.contains(&format!(" {}", remote.display())));
        assert!(
            !names_remote || call.contains(" config --end-of-options remote.origin.url "),
            "{calls:?}"
        );
    }
}
