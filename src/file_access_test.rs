use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::{env, process};

use crate::file_access::*;
use crate::testing::{TestDir, no_output};

/// A temporary directory that is not in the set of test directories: the
/// place "outside" for these tests. The tests make its contents with `std`.
struct Outside {
    path: PathBuf,
}

impl Outside {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let number = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!("knapsac-outside-{}-{number}", process::id()));
        fs::create_dir(&path).unwrap();
        let path = fs::canonicalize(path).unwrap();
        fs::write(path.join("file"), "outside\n").unwrap();
        fs::create_dir(path.join("dir")).unwrap();
        fs::write(path.join("dir").join("inner"), "inner\n").unwrap();
        Outside { path }
    }

    fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for Outside {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Every path in `dir`, with the contents of each file and the target of each
/// link.
fn snapshot(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut entries = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(path) = todo.pop() {
        let metadata = fs::symlink_metadata(&path).unwrap();
        let contents = if metadata.file_type().is_symlink() {
            format!("link to {}", fs::read_link(&path).unwrap().display())
        } else if metadata.is_dir() {
            for entry in fs::read_dir(&path).unwrap() {
                todo.push(entry.unwrap().path());
            }
            "directory".to_string()
        } else {
            fs::read_to_string(&path).unwrap()
        };
        entries.push((path, contents));
    }
    entries.sort();
    entries
}

fn assert_outside(result: Result<impl std::fmt::Debug, FileAccessError>, path: &Path) {
    match result {
        Err(FileAccessError::Outside { path: refused }) => assert_eq!(refused, path),
        other => panic!("expected `{}` to be outside, got {other:?}", path.display()),
    }
}

#[test]
fn paths_inside_a_test_directory_are_accepted() {
    let dir = TestDir::new();
    let file = dir.file("file", "inside\n");
    dir.dir("sub");
    for path in [
        dir.path().to_path_buf(),
        file.clone(),
        dir.join("new"),
        dir.path().join("missing/deeper/new"),
        dir.path().join("sub/../file"),
        dir.path().join("./sub/./new"),
    ] {
        check_path(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
    assert_eq!(read_to_string(&file).unwrap(), "inside\n");
}

#[test]
fn paths_outside_are_refused() {
    let _dir = TestDir::new();
    let outside = Outside::new();
    for path in [
        outside.path.clone(),
        outside.join("file"),
        outside.join("new"),
        outside.join("missing/deeper/new"),
        PathBuf::from("/"),
    ] {
        assert_outside(check_path(&path), &path);
    }
}

#[test]
fn a_relative_path_is_resolved_in_the_current_directory_and_refused() {
    let _dir = TestDir::new();
    // The tests run in KnapSaC's repository, which is not a test directory.
    let path = Path::new("Cargo.toml");
    assert_outside(read_to_string(path), path);
}

#[test]
fn paths_with_dot_dot_are_refused() {
    let dir = TestDir::new();
    let outside = Outside::new();
    let name = outside.path.file_name().unwrap();
    dir.dir("sub");
    for path in [
        dir.path().join(".."),
        dir.path().join("..").join(name).join("file"),
        dir.path().join("sub/../..").join(name).join("new"),
        // `missing` does not exist, so `..` removes it again.
        dir.path().join("missing/../..").join(name).join("file"),
    ] {
        assert_outside(check_path(&path), &path);
    }
}

#[test]
fn paths_through_a_symbolic_link_are_resolved() {
    let dir = TestDir::new();
    let outside = Outside::new();
    let inside = dir.dir("inside");
    symlink(&outside.path, dir.join("out")).unwrap();
    symlink(outside.join("new"), dir.join("dangling")).unwrap();
    symlink(&inside, dir.join("in")).unwrap();
    symlink("../..", inside.join("up")).unwrap();
    for path in [
        dir.join("out"),
        dir.path().join("out/file"),
        // The parent of a new file is outside.
        dir.path().join("out/new"),
        dir.path().join("out/missing/new"),
        // The target of the link does not exist yet.
        dir.join("dangling"),
        dir.path().join("in/up"),
        dir.path().join("in/up/file"),
    ] {
        assert_outside(check_path(&path), &path);
    }
    check_path(&dir.path().join("in/new")).unwrap();
}

#[test]
fn a_loop_of_symbolic_links_is_an_error() {
    let dir = TestDir::new();
    symlink(dir.join("b"), dir.join("a")).unwrap();
    symlink(dir.join("a"), dir.join("b")).unwrap();
    let result = check_path(&dir.join("a"));
    assert!(
        matches!(
            result,
            Err(FileAccessError::Io {
                operation: "resolve",
                ..
            })
        ),
        "{result:?}"
    );
}

#[test]
fn a_refused_operation_changes_nothing() {
    let dir = TestDir::new();
    let outside = Outside::new();
    let inside = dir.file("inside", "inside\n");
    symlink(&outside.path, dir.join("out")).unwrap();
    let name = outside.path.file_name().unwrap();
    let via_dot_dot = dir.path().join("..").join(name);
    let before = (snapshot(&outside.path), snapshot(dir.path()));

    let via_link = dir.join("out");
    for base in [outside.path.clone(), via_link, via_dot_dot] {
        let file = base.join("file");
        let sub = base.join("dir");
        assert_outside(read(&file), &file);
        assert_outside(write(&file, "changed"), &file);
        assert_outside(write(&base.join("new"), "new"), &base.join("new"));
        assert_outside(create_dir(&base.join("new")), &base.join("new"));
        let deep = base.join("a/b/c");
        assert_outside(create_dir_all(&deep), &deep);
        assert_outside(remove_file(&file), &file);
        assert_outside(remove_dir(&sub), &sub);
        assert_outside(remove_dir_all(&sub), &sub);
        assert_outside(rename(&inside, &base.join("moved")), &base.join("moved"));
        assert_outside(rename(&file, &dir.join("moved")), &file);
        assert_outside(read_dir(&sub), &sub);
        assert_outside(metadata(&file), &file);
        assert_outside(exists(&file), &file);
    }
    assert_eq!((snapshot(&outside.path), snapshot(dir.path())), before);
}

#[test]
fn operations_inside_work() {
    let dir = TestDir::new();
    let sub = dir.join("sub");
    create_dir_all(&sub.join("a/b")).unwrap();
    write(&sub.join("a/file"), "text").unwrap();
    assert_eq!(read(&sub.join("a/file")).unwrap(), b"text");
    rename(&sub.join("a/file"), &sub.join("moved")).unwrap();
    assert_eq!(
        read_dir(&sub).unwrap(),
        vec![sub.join("a"), sub.join("moved")]
    );
    assert!(exists(&sub.join("moved")).unwrap());
    remove_file(&sub.join("moved")).unwrap();
    remove_dir(&sub.join("a/b")).unwrap();
    remove_dir_all(&sub).unwrap();
    assert!(!exists(&sub).unwrap());
}

#[test]
fn removing_a_directory_does_not_follow_links_outside() {
    let dir = TestDir::new();
    let outside = Outside::new();
    let sub = dir.dir("sub");
    symlink(&outside.path, sub.join("out")).unwrap();
    let before = snapshot(&outside.path);
    remove_dir_all(&sub).unwrap();
    assert_eq!(snapshot(&outside.path), before);
}

#[test]
fn a_directory_outside_the_temporary_directory_is_not_added() {
    // KnapSaC's repository is outside the temporary directory, and is a Git
    // repository too.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"));
    let result = add_test_dir(path);
    assert!(
        matches!(
            result,
            Err(FileAccessError::NotATestDir {
                reason: NotATestDir::OutsideTempDir { .. },
                ..
            })
        ),
        "{result:?}"
    );
    let result = add_test_dir(&env::temp_dir());
    assert!(
        matches!(
            result,
            Err(FileAccessError::NotATestDir {
                reason: NotATestDir::OutsideTempDir { .. },
                ..
            })
        ),
        "{result:?}"
    );
}

#[test]
fn a_directory_inside_a_repository_is_not_added() {
    let dir = TestDir::new();
    let repository = dir.repository("repository", &[]);
    let sub = repository.join("sub");
    create_dir(&sub).unwrap();
    for path in [&repository, &sub] {
        match add_test_dir(path) {
            Err(FileAccessError::NotATestDir {
                reason: NotATestDir::InRepository { repository: found },
                ..
            }) => assert_eq!(found, repository),
            other => panic!("{other:?}"),
        }
        assert!(!is_test_dir(path));
    }
}

#[test]
fn a_relative_or_missing_directory_is_not_added() {
    let dir = TestDir::new();
    let result = add_test_dir(Path::new("relative"));
    assert!(
        matches!(
            result,
            Err(FileAccessError::NotATestDir {
                reason: NotATestDir::NotAbsolute,
                ..
            })
        ),
        "{result:?}"
    );
    let result = add_test_dir(&dir.join("missing"));
    assert!(
        matches!(
            result,
            Err(FileAccessError::NotATestDir {
                reason: NotATestDir::Unresolved(_),
                ..
            })
        ),
        "{result:?}"
    );
    let file = dir.file("file", "");
    let result = add_test_dir(&file);
    assert!(
        matches!(
            result,
            Err(FileAccessError::NotATestDir {
                reason: NotATestDir::NotADirectory,
                ..
            })
        ),
        "{result:?}"
    );
}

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
fn a_failed_rename_names_both_paths() {
    let dir = TestDir::new();
    let from = dir.join("missing");
    let to = dir.join("new");
    let error = rename(&from, &to).unwrap_err();
    match &error {
        FileAccessError::Rename { from: f, to: t, .. } => {
            assert_eq!(f, &from);
            assert_eq!(t, &to);
        }
        other => panic!("{other:?}"),
    }
    let message = error.to_string();
    assert!(message.contains(&from.display().to_string()), "{message}");
    assert!(message.contains(&to.display().to_string()), "{message}");
}

#[test]
fn an_unsafe_temporary_directory_is_refused() {
    let dir = TestDir::new();
    let home = dir.dir("home");
    for (temp_dir, home) in [
        (Path::new("/"), None),
        (Path::new("/"), Some(home.as_path())),
        (Path::new("."), None),
        (Path::new("tmp"), Some(home.as_path())),
        (home.as_path(), Some(home.as_path())),
        (dir.path(), Some(home.as_path())),
    ] {
        assert!(
            matches!(
                check_temp_dir(temp_dir, home),
                Err(NotATestDir::UnsafeTempDir { .. })
            ),
            "`{}` with home {home:?} was accepted",
            temp_dir.display()
        );
    }
}

#[test]
fn a_temporary_directory_beside_the_home_directory_is_accepted() {
    let dir = TestDir::new();
    let home = dir.dir("home");
    let temp_dir = dir.dir("tmp");
    assert_eq!(check_temp_dir(&temp_dir, Some(&home)).unwrap(), temp_dir);
    assert_eq!(check_temp_dir(&temp_dir, None).unwrap(), temp_dir);
    // Inside the home directory is allowed, as with `TMPDIR=~/tmp`.
    let inner = home.join("tmp");
    create_dir(&inner).unwrap();
    assert_eq!(check_temp_dir(&inner, Some(&home)).unwrap(), inner);
}

#[test]
fn find_program_looks_outside_without_reading_the_program() {
    let dir = TestDir::new();
    let outside = Outside::new();
    let empty = dir.dir("empty");
    let program = outside.join("program");
    fs::write(&program, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let data = outside.join("data");
    fs::write(&data, "data\n").unwrap();
    let search_path = env::join_paths([empty.as_path(), &outside.path]).unwrap();

    assert_eq!(
        find_program(OsStr::new("program"), &search_path),
        Some(program.clone())
    );
    assert_eq!(find_program(OsStr::new("data"), &search_path), None);
    assert_eq!(find_program(OsStr::new("missing"), &search_path), None);
    assert_eq!(find_program(OsStr::new("dir"), &search_path), None);
    assert_eq!(find_program(OsStr::new(""), &search_path), None);
    assert_eq!(
        find_program(program.as_os_str(), OsStr::new("")),
        Some(program.clone())
    );
    assert_eq!(find_program(data.as_os_str(), &search_path), None);
    // Nothing else outside is read.
    assert_outside(read(&program), &program);
}

#[test]
fn list_dir_gives_name_size_and_time_of_change_outside() {
    let _dir = TestDir::new();
    let outside = Outside::new();
    let before = snapshot(&outside.path);
    let listed = list_dir(&outside.path).unwrap();
    let expected: Vec<FileInfo> = ["dir", "file"]
        .iter()
        .map(|name| {
            let metadata = fs::metadata(outside.join(name)).unwrap();
            FileInfo {
                name: name.into(),
                size: metadata.len(),
                modified: metadata.modified().unwrap(),
            }
        })
        .collect();
    assert_eq!(listed, expected);
    assert_eq!(listed[1].size, "outside\n".len() as u64);
    assert_eq!(snapshot(&outside.path), before);
    // Nothing else outside is read.
    assert_outside(read_dir(&outside.path), &outside.path);
}

#[test]
fn create_new_does_not_overwrite() {
    let dir = TestDir::new();
    let path = dir.join("new.txt");
    create_new(&path, "new\n").unwrap();
    assert_eq!(read_to_string(&path).unwrap(), "new\n");
    match create_new(&path, "other\n") {
        Err(FileAccessError::Io { source, .. }) => {
            assert_eq!(source.kind(), std::io::ErrorKind::AlreadyExists);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(read_to_string(&path).unwrap(), "new\n");
    // A symbolic link is not followed, also when its target is missing.
    let link = dir.join("link");
    symlink(dir.join("missing"), &link).unwrap();
    assert!(create_new(&link, "new\n").is_err());
    assert!(!exists(&dir.join("missing")).unwrap());
    let outside = Outside::new();
    assert_outside(
        create_new(&outside.join("new.txt"), ""),
        &outside.join("new.txt"),
    );
}

#[test]
fn write_synced_writes_the_file() {
    let dir = TestDir::new();
    let path = dir.file("file.txt", "old contents\n");
    write_synced(&path, "new\n").unwrap();
    assert_eq!(read_to_string(&path).unwrap(), "new\n");
    let outside = Outside::new();
    assert_outside(
        write_synced(&outside.join("new.txt"), ""),
        &outside.join("new.txt"),
    );
    assert!(!outside.join("new.txt").exists());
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
