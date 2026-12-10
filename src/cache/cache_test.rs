use std::ffi::OsStr;
use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};
use std::{env, fs, thread};

use crate::cache::keys::{PackageKey, RepoKey, ShortHash};
use crate::cache::*;
use crate::file_access;
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::{Commit, ModuleName, PackageName};
use crate::output::{Output, Verbosity};
use crate::testing::{OutputBuffer, TestDir, no_output};

const COMMIT: &str = "3147391d946bb4b6c68edd901f2add6ac1f31f8c";

fn source_entry() -> Entry {
    let url = GitUrl::new("https://gitlab.com/sac/numerics.git").unwrap();
    Entry::source(&RepoKey::new(&url), &Commit::new(COMMIT).unwrap())
}

fn build_entry() -> Entry {
    let url = GitUrl::new("https://gitlab.com/sac/numerics.git").unwrap();
    let package = PackageKey::new(&PackageName::new("blas").unwrap(), &url);
    Entry::build(
        &package,
        &ModuleName::new("Blas").unwrap(),
        &ShortHash::of(b"build"),
    )
}

fn open(dir: &TestDir) -> Cache {
    Cache::open(&dir.path().join("cache"), &no_output()).unwrap()
}

/// Makes `entry` as a directory with one file.
fn make_dir(cache: &Cache, entry: &Entry, contents: &str) -> Result<PathBuf, CacheError> {
    cache.make_entry(entry, "makes it", &no_output(), |tmp| {
        file_access::create_dir(&tmp.entry)?;
        file_access::write(&tmp.entry.join("file"), contents)?;
        Ok(())
    })
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

fn set_modified(path: &Path, time: SystemTime) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(time)
        .unwrap();
}

/// Waits until `done` holds, for at most a minute.
fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "timed out waiting until {what}"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn the_cache_is_created_with_its_parents_and_its_version() {
    let dir = TestDir::new();
    let root = dir.path().join("a/b/cache");
    let cache = Cache::open(&root, &no_output()).unwrap();
    assert_eq!(cache.root(), root);
    assert_eq!(fs::read_to_string(root.join("version")).unwrap(), "1\n");
    assert!(root.join("cache.lock").is_file());
    // Nothing of making `version` is left in `tmp/`.
    assert_eq!(fs::read_dir(root.join("tmp")).unwrap().count(), 0);
    drop(cache);
    // An existing cache is opened again.
    open_existing(&root);
}

fn open_existing(root: &Path) {
    Cache::open(root, &no_output()).unwrap();
    assert_eq!(fs::read_to_string(root.join("version")).unwrap(), "1\n");
}

#[test]
fn a_cache_with_another_version_is_refused() {
    let dir = TestDir::new();
    let root = dir.dir("cache");
    fs::write(root.join("version"), "2\n").unwrap();
    let error = Cache::open(&root, &no_output()).unwrap_err();
    assert!(
        matches!(&error, CacheError::WrongFormat { path, found } if *path == root && found == "2"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        format!(
            "the cache `{}` has the format `2` instead of `1`, so another version of KnapSaC made it; removing it is safe",
            root.display()
        )
    );
    assert_eq!(fs::read_to_string(root.join("version")).unwrap(), "2\n");
}

#[test]
fn a_location_with_a_space_or_another_forbidden_character_is_refused() {
    let dir = TestDir::new();
    for (name, character) in [
        ("my cache", ' '),
        ("tab\tcache", '\t'),
        ("$cache", '$'),
        ("a(b", '('),
        ("q\"", '"'),
        ("x~", '~'),
        ("hash#", '#'),
    ] {
        let root = dir.path().join(name).join("cache");
        let error = Cache::open(&root, &no_output()).unwrap_err();
        assert!(
            matches!(&error, CacheError::ForbiddenCharacter { path, character: c }
                if *path == root && *c == character),
            "{name}: {error:?}"
        );
        assert!(error.to_string().contains("KNAPSAC_HOME"), "{error}");
        assert!(!exists(&dir.path().join(name)), "{name} was created");
    }
    let error = Cache::open(Path::new("cache"), &no_output()).unwrap_err();
    assert!(matches!(error, CacheError::NotAbsolute { .. }), "{error:?}");
}

#[test]
fn a_location_outside_the_test_directories_is_refused() {
    let dir = TestDir::new();
    let outside = dir
        .path()
        .parent()
        .unwrap()
        .join("knapsac-not-a-test-dir-cache");
    let error = Cache::open(&outside, &no_output()).unwrap_err();
    assert!(
        matches!(
            &error,
            CacheError::FileAccess(file_access::FileAccessError::Outside { .. })
        ),
        "{error:?}"
    );
    assert!(!exists(&outside));
}

#[test]
fn the_paths_of_entries_follow_the_layout() {
    let dir = TestDir::new();
    let cache = open(&dir);
    let url = GitUrl::new("https://gitlab.com/sac/numerics.git").unwrap();
    let repo = RepoKey::new(&url);
    let commit = Commit::new(COMMIT).unwrap();
    let package = PackageKey::new(&PackageName::new("blas").unwrap(), &url);
    let identity = ShortHash::of(b"identity");
    let source = Entry::source(&repo, &commit);
    assert_eq!(source.path(), Path::new(&format!("src/{repo}/{COMMIT}")));
    assert_eq!(
        Entry::manifest(&repo, &commit).path(),
        Path::new(&format!("manifest/{repo}/{COMMIT}"))
    );
    assert_eq!(
        Entry::scan(&package, &commit, &identity).path(),
        Path::new(&format!("scan/{package}/{COMMIT}/{identity}.toml"))
    );
    assert_eq!(
        build_entry().path(),
        Path::new(&format!("build/{package}/Blas/{}", ShortHash::of(b"build")))
    );
    let script = Entry::script(&package, &commit, &identity);
    assert_eq!(
        script.path(),
        Path::new(&format!("script/{package}/{COMMIT}/{identity}"))
    );
    assert_eq!(
        cache.use_path(&script, Use::Compiled),
        cache
            .root()
            .join(format!("script/{package}/{COMMIT}/{identity}.compiled"))
    );
    assert_eq!(
        cache.use_path(&script, Use::Ran),
        cache
            .root()
            .join(format!("script/{package}/{COMMIT}/{identity}.ran"))
    );
    let root = cache.root();
    assert_eq!(
        cache.tmp_paths(&source),
        TmpPaths {
            entry: root.join(format!("tmp/src/{repo}/{COMMIT}")),
            git: root.join(format!("tmp/src/{repo}/{COMMIT}.git")),
            cwd: root.join(format!("tmp/src/{repo}/{COMMIT}.cwd")),
        }
    );
    assert_eq!(
        cache.use_path(&source, Use::Used),
        root.join(format!("src/{repo}/{COMMIT}.used"))
    );
}

#[test]
fn an_entry_is_made_once_and_then_used() {
    let dir = TestDir::new();
    let cache = open(&dir);
    let entry = source_entry();
    let path = make_dir(&cache, &entry, "first").unwrap();
    assert_eq!(path, cache.entry_path(&entry));
    assert_eq!(fs::read_to_string(path.join("file")).unwrap(), "first");
    let again = cache
        .make_entry(
            &entry,
            "makes it",
            &no_output(),
            |_| -> Result<(), CacheError> { panic!("an existing entry is made again") },
        )
        .unwrap();
    assert_eq!(again, path);
    let tmp = cache.tmp_paths(&entry);
    assert!(!exists(&tmp.entry) && !exists(&tmp.git) && !exists(&tmp.cwd));
    assert!(
        cache
            .root()
            .join("locks")
            .join(entry.path())
            .with_extension("lock")
            .is_file()
    );
}

#[test]
fn leftovers_of_an_interrupted_run_are_removed_before_the_entry_is_made() {
    let dir = TestDir::new();
    let cache = open(&dir);
    let entry = source_entry();
    let tmp = cache.tmp_paths(&entry);
    fs::create_dir_all(tmp.entry.join("half")).unwrap();
    fs::write(tmp.entry.join("half/file"), "old").unwrap();
    fs::create_dir_all(tmp.git.join("objects")).unwrap();
    fs::write(&tmp.cwd, "a file instead of a directory").unwrap();
    let path = cache
        .make_entry(&entry, "makes it", &no_output(), |paths| {
            assert_eq!(*paths, tmp);
            for leftover in [&paths.entry, &paths.git, &paths.cwd] {
                assert!(!exists(leftover), "{} is left", leftover.display());
            }
            file_access::create_dir(&paths.entry)?;
            file_access::create_dir(&paths.git)?;
            file_access::create_dir(&paths.cwd)?;
            file_access::write(&paths.entry.join("file"), "new")?;
            Ok::<(), CacheError>(())
        })
        .unwrap();
    assert_eq!(fs::read_dir(&path).unwrap().count(), 1);
    assert_eq!(fs::read_to_string(path.join("file")).unwrap(), "new");
    assert!(!exists(&tmp.entry) && !exists(&tmp.git) && !exists(&tmp.cwd));
}

#[test]
fn a_failed_write_leaves_no_entry_and_nothing_in_tmp() {
    let dir = TestDir::new();
    let cache = open(&dir);
    for (entry, uses) in [
        (source_entry(), &[Use::Used][..]),
        (build_entry(), &[Use::Compiled, Use::Ran][..]),
    ] {
        let tmp = cache.tmp_paths(&entry);
        let error = cache
            .make_entry(&entry, "makes it", &no_output(), |paths| {
                file_access::create_dir(&paths.entry)?;
                file_access::write(&paths.entry.join("file"), "half")?;
                file_access::create_dir(&paths.git)?;
                file_access::create_dir(&paths.cwd)?;
                file_access::read(&paths.entry.join("missing"))?;
                Ok::<(), CacheError>(())
            })
            .unwrap_err();
        assert!(
            matches!(
                &error,
                CacheError::FileAccess(file_access::FileAccessError::Io {
                    operation: "read",
                    ..
                })
            ),
            "{error:?}"
        );
        assert!(!exists(&cache.entry_path(&entry)));
        assert!(!exists(&tmp.entry) && !exists(&tmp.git) && !exists(&tmp.cwd));
        for &kind in uses {
            assert!(!exists(&cache.use_path(&entry, kind)), "{kind:?}");
        }
        // The next attempt makes the entry.
        make_dir(&cache, &entry, "second").unwrap();
    }
}

#[test]
fn a_make_that_leaves_no_entry_in_tmp_is_an_error() {
    let dir = TestDir::new();
    let cache = open(&dir);
    let entry = source_entry();
    let error = cache
        .make_entry(&entry, "makes it", &no_output(), |paths| {
            file_access::create_dir(&paths.git)?;
            Ok::<(), CacheError>(())
        })
        .unwrap_err();
    assert!(
        matches!(
            &error,
            CacheError::FileAccess(file_access::FileAccessError::Rename { .. })
        ),
        "{error:?}"
    );
    let tmp = cache.tmp_paths(&entry);
    assert!(!exists(&cache.entry_path(&entry)) && !exists(&tmp.git));
    assert!(!exists(&cache.use_path(&entry, Use::Used)));
}

#[test]
fn a_scan_entry_is_a_file() {
    let dir = TestDir::new();
    let cache = open(&dir);
    let url = GitUrl::new("/srv/numerics").unwrap();
    let package = PackageKey::new(&PackageName::new("blas").unwrap(), &url);
    let entry = Entry::scan(
        &package,
        &Commit::new(COMMIT).unwrap(),
        &ShortHash::of(b"id"),
    );
    let path = cache
        .make_entry(&entry, "scans blas", &no_output(), |tmp| {
            file_access::write(&tmp.entry, "[modules]\n")?;
            Ok::<(), CacheError>(())
        })
        .unwrap();
    assert_eq!(fs::read_to_string(path).unwrap(), "[modules]\n");
}

#[test]
fn the_use_files_are_made_with_the_entry() {
    let dir = TestDir::new();
    let cache = open(&dir);
    let before = SystemTime::now() - Duration::from_secs(1);
    let source = source_entry();
    make_dir(&cache, &source, "").unwrap();
    let used = cache.use_path(&source, Use::Used);
    assert_eq!(fs::read_to_string(&used).unwrap(), "");
    assert!(modified(&used) >= before);

    let build = build_entry();
    make_dir(&cache, &build, "").unwrap();
    for kind in [Use::Compiled, Use::Ran] {
        let path = cache.use_path(&build, kind);
        assert_eq!(fs::read_to_string(&path).unwrap(), "", "{kind:?}");
    }

    // Manifest entries record no use: only the entry is in its directory.
    let url = GitUrl::new("https://gitlab.com/sac/numerics.git").unwrap();
    let manifest = Entry::manifest(&RepoKey::new(&url), &Commit::new(COMMIT).unwrap());
    let path = make_dir(&cache, &manifest, "").unwrap();
    assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
}

#[test]
fn recording_a_use_sets_the_time_of_change_of_its_file_only() {
    let dir = TestDir::new();
    let cache = open(&dir);
    let build = build_entry();
    make_dir(&cache, &build, "").unwrap();
    let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let compiled = cache.use_path(&build, Use::Compiled);
    let ran = cache.use_path(&build, Use::Ran);
    set_modified(&compiled, old);
    set_modified(&ran, old);
    cache.record_use(&build, Use::Ran).unwrap();
    assert!(modified(&ran) > old);
    assert_eq!(modified(&compiled), old);
    cache.record_use(&build, Use::Compiled).unwrap();
    assert!(modified(&compiled) > old);

    let source = source_entry();
    make_dir(&cache, &source, "").unwrap();
    let used = cache.use_path(&source, Use::Used);
    set_modified(&used, old);
    cache.record_use(&source, Use::Used).unwrap();
    assert!(modified(&used) > old);
    // A missing use file is created again.
    fs::remove_file(&used).unwrap();
    cache.record_use(&source, Use::Used).unwrap();
    assert!(used.is_file());
}

#[test]
#[should_panic(expected = "does not record")]
fn a_source_entry_does_not_record_builds() {
    let dir = TestDir::new();
    open(&dir).use_path(&source_entry(), Use::Compiled);
}

#[test]
fn opening_waits_for_the_exclusive_lock_and_says_so_once() {
    let dir = TestDir::new();
    let root = dir.path().join("cache");
    drop(Cache::open(&root, &no_output()).unwrap());
    let exclusive = file_access::open_lock_file(&root.join("cache.lock")).unwrap();
    exclusive.lock().unwrap();
    let buffer = OutputBuffer::default();
    let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
    let opener = thread::spawn(move || Cache::open(&root, &output).map(drop));
    wait_until("it waits", || !buffer.text().is_empty());
    assert!(!opener.is_finished());
    exclusive.unlock().unwrap();
    opener.join().unwrap().unwrap();
    assert_eq!(
        buffer.text(),
        "Waiting for another KnapSaC process that removes entries from the cache\n"
    );
}

/// The environment variables of [`entry_helper_process`].
const HELPER_DIR: &str = "KNAPSAC_CACHE_TEST_DIR";
const HELPER_ROLE: &str = "KNAPSAC_CACHE_TEST_ROLE";

/// Not a test, but the other process of
/// [`two_processes_make_the_same_entry_once_and_both_use_it`], which runs it
/// with the variables above. It opens the cache in the test directory, and
/// makes the source entry, if it has to, as the role says:
///
/// - `first` creates `started` when it starts making the entry, and finishes
///   only once `go` exists.
/// - `second` makes it at once.
///
/// Each one that makes the entry creates `made-<role>`.
#[test]
#[ignore = "run by another test as a separate process"]
fn entry_helper_process() {
    let (Some(dir), Some(role)) = (env::var_os(HELPER_DIR), env::var(HELPER_ROLE).ok()) else {
        return;
    };
    let dir = file_access::add_test_dir(Path::new(&dir)).unwrap();
    let output = Output::new(Verbosity::Normal, false);
    let cache = Cache::open(&dir.join("cache"), &output).unwrap();
    let path = cache
        .make_entry(
            &source_entry(),
            "downloads numerics 3147391d…",
            &output,
            |tmp| {
                file_access::write(&dir.join(format!("made-{role}")), "")?;
                if role == "first" {
                    file_access::write(&dir.join("started"), "")?;
                    wait_until("`go` exists", || dir.join("go").exists());
                }
                file_access::create_dir(&tmp.entry)?;
                file_access::write(&tmp.entry.join("file"), &role)?;
                Ok::<(), CacheError>(())
            },
        )
        .unwrap();
    // Both use the entry.
    file_access::write(
        &dir.join(format!("used-{role}")),
        file_access::read(&path.join("file")).unwrap(),
    )
    .unwrap();
}

fn helper(dir: &TestDir, role: &str) -> Child {
    Command::new(env::current_exe().unwrap())
        .args([
            "cache::cache_test::entry_helper_process",
            "--exact",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(HELPER_DIR, dir.path())
        .env(HELPER_ROLE, role)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn finish(child: Child, role: &str) -> String {
    let result = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&result.stderr).into_owned();
    assert!(
        result.status.success(),
        "{role}: {}\n{}\n{stderr}",
        result.status,
        String::from_utf8_lossy(&result.stdout)
    );
    stderr
}

#[test]
fn two_processes_make_the_same_entry_once_and_both_use_it() {
    let dir = TestDir::new();
    let first = helper(&dir, "first");
    wait_until("the first process makes the entry", || {
        dir.join("started").exists()
    });
    let mut second = helper(&dir, "second");

    // The second process waits for the lock that the first holds.
    let mut second_stderr = BufReader::new(second.stderr.take().unwrap());
    let mut line = String::new();
    second_stderr.read_line(&mut line).unwrap();
    assert_eq!(
        line,
        "Waiting for another KnapSaC process that downloads numerics 3147391d…\n"
    );
    fs::write(dir.join("go"), "").unwrap();

    let mut rest = String::new();
    second_stderr.read_to_string(&mut rest).unwrap();
    finish(second, "second");
    finish(first, "first");
    assert!(!rest.contains("Waiting"), "it says it waits twice: {rest}");

    assert!(dir.join("made-first").exists());
    assert!(
        !dir.join("made-second").exists(),
        "the entry was made twice"
    );
    for role in ["first", "second"] {
        assert_eq!(
            fs::read_to_string(dir.path().join(format!("used-{role}"))).unwrap(),
            "first",
            "{role}"
        );
    }
}

#[test]
fn knapsac_home_must_be_absolute() {
    let default = Some(PathBuf::from("/default/knapsac"));
    assert_eq!(
        location(Some(OsStr::new("/elsewhere")), default.clone()).unwrap(),
        Path::new("/elsewhere")
    );
    assert_eq!(
        location(None, default).unwrap(),
        Path::new("/default/knapsac")
    );
    for relative in ["", "cache", "./cache"] {
        let error = location(Some(OsStr::new(relative)), None).unwrap_err();
        assert!(
            matches!(&error, CacheError::HomeNotAbsolute { path } if path == Path::new(relative)),
            "{error:?}"
        );
    }
    assert!(matches!(
        location(None, None).unwrap_err(),
        CacheError::NoHomeDirectory
    ));
}

#[test]
fn the_default_location_follows_the_platform() {
    let home = Some(Path::new("/home/me"));
    if cfg!(target_os = "macos") {
        assert_eq!(
            default_location(Some(OsStr::new("/xdg")), home).unwrap(),
            Path::new("/home/me/Library/Caches/knapsac")
        );
    } else {
        assert_eq!(
            default_location(Some(OsStr::new("/xdg")), home).unwrap(),
            Path::new("/xdg/knapsac")
        );
        assert_eq!(
            default_location(Some(OsStr::new("relative")), home).unwrap(),
            Path::new("/home/me/.cache/knapsac")
        );
        assert_eq!(
            default_location(None, home).unwrap(),
            Path::new("/home/me/.cache/knapsac")
        );
        assert_eq!(
            default_location(Some(OsStr::new("/xdg")), None).unwrap(),
            Path::new("/xdg/knapsac")
        );
    }
    assert_eq!(default_location(None, None), None);
}

/// The permissions of a path, without following a symbolic link.
fn mode(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn no_file_or_directory_of_a_new_source_entry_can_be_written() {
    let dir = TestDir::new();
    let cache = open(&dir);
    // A directory outside the entry, which a link in it points to.
    let outside = dir.dir("outside");
    fs::set_permissions(&outside, fs::Permissions::from_mode(0o775)).unwrap();
    let path = cache
        .make_entry(&source_entry(), "makes it", &no_output(), |tmp| {
            file_access::create_dir_all(&tmp.entry.join("src/sub"))?;
            file_access::write(&tmp.entry.join("KnapSaC.toml"), "[package]\n")?;
            file_access::write(&tmp.entry.join("src/sub/fft.sac"), "module fft;\n")?;
            symlink(&outside, tmp.entry.join("src/outside")).unwrap();
            Ok::<(), CacheError>(())
        })
        .unwrap();
    for relative in ["", "src", "src/sub", "KnapSaC.toml", "src/sub/fft.sac"] {
        let path = path.join(relative);
        assert_eq!(mode(&path) & 0o222, 0, "{} is writable", path.display());
    }
    for file in ["KnapSaC.toml", "src/sub/fft.sac"] {
        let error = fs::write(path.join(file), "changed").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied, "{file}");
    }
    for new in ["new", "src/new", "src/sub/new"] {
        let error = fs::write(path.join(new), "new").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied, "{new}");
        let error = fs::create_dir(path.join(new)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied, "{new}");
    }
    // The link is not followed.
    assert_eq!(mode(&outside), 0o775);
    // Other entries stay writable.
    let build = make_dir(&cache, &build_entry(), "built").unwrap();
    assert_eq!(mode(&build) & 0o200, 0o200);
    assert_eq!(mode(&build.join("file")) & 0o200, 0o200);
}

/// Makes `path` and everything in it read-only, as a source entry.
fn make_read_only(path: &Path) {
    file_access::remove_write_permission_inside(path).unwrap();
    file_access::remove_write_permission(path).unwrap();
}

#[test]
fn a_leftover_read_only_entry_in_tmp_is_removed_before_the_entry_is_made() {
    let dir = TestDir::new();
    let cache = open(&dir);
    let entry = source_entry();
    let tmp = cache.tmp_paths(&entry);
    fs::create_dir_all(tmp.entry.join("half/sub")).unwrap();
    fs::write(tmp.entry.join("half/sub/file"), "old").unwrap();
    make_read_only(&tmp.entry);
    let path = make_dir(&cache, &entry, "new").unwrap();
    assert_eq!(fs::read_dir(&path).unwrap().count(), 1);
    assert_eq!(fs::read_to_string(path.join("file")).unwrap(), "new");
    assert!(!exists(&tmp.entry));
}

#[test]
fn a_failed_make_with_read_only_directories_leaves_nothing_in_tmp() {
    let dir = TestDir::new();
    let cache = open(&dir);
    let entry = source_entry();
    let tmp = cache.tmp_paths(&entry);
    cache
        .make_entry(&entry, "makes it", &no_output(), |paths| {
            file_access::create_dir_all(&paths.entry.join("sub"))?;
            file_access::write(&paths.entry.join("sub/file"), "half")?;
            file_access::create_dir_all(&paths.git.join("objects"))?;
            file_access::write(&paths.git.join("objects/pack"), "half")?;
            make_read_only(&paths.entry);
            make_read_only(&paths.git);
            file_access::read(&paths.entry.join("missing"))?;
            Ok::<(), CacheError>(())
        })
        .unwrap_err();
    assert!(!exists(&cache.entry_path(&entry)));
    assert!(!exists(&tmp.entry) && !exists(&tmp.git) && !exists(&tmp.cwd));
}
