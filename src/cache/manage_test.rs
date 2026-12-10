use std::fs::{self, FileTimes};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use crate::cache::keys::{PackageKey, RepoKey, ShortHash};
use crate::cache::manage::Listed;
use crate::cache::{Cache, CacheError, Entry, EntryKind, Use};
use crate::file_access;
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::{Commit, ModuleName, PackageName};
use crate::output::{Output, Verbosity};
use crate::testing::{OutputBuffer, TestDir, no_output};

const OLD: &str = "3147391d946bb4b6c68edd901f2add6ac1f31f8c";
const NEW: &str = "a4e17c3b90d25f68e1b7c4a09d3f62e85b1c7a40";
const DAY: Duration = Duration::from_secs(86_400);

fn url() -> GitUrl {
    GitUrl::new("https://gitlab.com/sac/numerics.git").unwrap()
}

fn commit(commit: &str) -> Commit {
    Commit::new(commit).unwrap()
}

fn source(commit_name: &str) -> Entry {
    Entry::source(&RepoKey::new(&url()), &commit(commit_name))
}

fn manifest() -> Entry {
    Entry::manifest(&RepoKey::new(&url()), &commit(OLD))
}

fn package() -> PackageKey {
    PackageKey::new(&PackageName::new("blas").unwrap(), &url())
}

fn scan() -> Entry {
    Entry::scan(&package(), &commit(OLD), &ShortHash::of(b"identity"))
}

fn build() -> Entry {
    Entry::build(
        &package(),
        &ModuleName::new("Blas").unwrap(),
        &ShortHash::of(b"build"),
    )
}

fn root(dir: &TestDir) -> PathBuf {
    dir.path().join("cache")
}

/// Makes an entry with `files`, each a relative path and its contents.
fn make(cache: &Cache, entry: &Entry, files: &[(&str, &str)]) -> PathBuf {
    cache
        .make_entry(entry, "makes it", &no_output(), |tmp| {
            if files.is_empty() {
                // A scan entry is a file.
                file_access::write(&tmp.entry, "[modules]\n")?;
            }
            for (name, contents) in files {
                let path = tmp.entry.join(name);
                file_access::create_dir_all(path.parent().unwrap())?;
                file_access::write(&path, contents)?;
            }
            Ok::<(), CacheError>(())
        })
        .unwrap()
}

fn set_modified(path: &Path, time: SystemTime) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(time)
        .unwrap();
}

fn set_accessed(path: &Path, time: SystemTime) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_times(FileTimes::new().set_accessed(time))
        .unwrap();
}

/// A cache with one entry of each kind, and the copy of the index. The
/// first source entry was used 30 days ago, the second 1 day ago. The build
/// entry was compiled 40 days ago and run 20 days ago, and its module library
/// was loaded 5 days ago.
struct Filled {
    now: SystemTime,
    library: PathBuf,
}

fn fill(cache: &Cache) -> Filled {
    let now = SystemTime::now();
    make(cache, &source(OLD), &[("KnapSaC.toml", "12345")]);
    set_modified(&cache.use_path(&source(OLD), Use::Used), now - 30 * DAY);
    make(cache, &source(NEW), &[("a/b.sac", "1234567")]);
    set_modified(&cache.use_path(&source(NEW), Use::Used), now - DAY);
    make(cache, &manifest(), &[("KnapSaC.toml", "123")]);
    make(cache, &scan(), &[]);
    let path = make(
        cache,
        &build(),
        &[
            ("tree/host/seq/libBlasTree.so", "tree"),
            ("host/seq/libBlasMod.so", "library"),
            ("build.toml", "b"),
        ],
    );
    set_modified(&cache.use_path(&build(), Use::Compiled), now - 40 * DAY);
    set_modified(&cache.use_path(&build(), Use::Ran), now - 20 * DAY);
    let library = path.join("host/seq/libBlasMod.so");
    set_accessed(&library, now - 5 * DAY);
    // The tree and `build.toml` are not module libraries.
    set_accessed(&path.join("tree/host/seq/libBlasTree.so"), now);
    set_accessed(&path.join("build.toml"), now);
    file_access::create_dir_all(&cache.root().join("index")).unwrap();
    file_access::write(&cache.root().join("index/index.toml"), "12").unwrap();
    file_access::write(&cache.root().join("index/etag"), "\"e\"").unwrap();
    Filled { now, library }
}

fn listed(kind: EntryKind, entry: &Entry, last_use: Option<SystemTime>, size: u64) -> Listed {
    Listed {
        kind,
        path: entry.path().to_path_buf(),
        last_use,
        size,
    }
}

/// The entries of `fill`, in the order of the list.
fn filled_entries(filled: &Filled) -> Vec<Listed> {
    let now = filled.now;
    vec![
        listed(EntryKind::Source, &source(OLD), Some(now - 30 * DAY), 5),
        listed(EntryKind::Build, &build(), Some(now - 5 * DAY), 12),
        listed(EntryKind::Source, &source(NEW), Some(now - DAY), 7),
        listed(EntryKind::Manifest, &manifest(), None, 3),
        listed(EntryKind::Scan, &scan(), None, 10),
        Listed {
            kind: EntryKind::Index,
            path: PathBuf::from("index"),
            last_use: None,
            size: 5,
        },
    ]
}

/// The names in a directory, sorted.
fn names(dir: &Path) -> Vec<String> {
    file_access::read_dir(dir)
        .unwrap()
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn for_removal(dir: &TestDir) -> Cache {
    Cache::open_for_removal(&root(dir), &no_output())
        .unwrap()
        .unwrap()
}

#[test]
fn the_entries_have_their_last_use_and_size_oldest_first() {
    let dir = TestDir::new();
    let cache = Cache::open(&root(&dir), &no_output()).unwrap();
    let filled = fill(&cache);
    assert_eq!(cache.entries().unwrap(), filled_entries(&filled));
}

#[test]
fn the_last_access_of_a_module_library_is_a_use_of_its_build() {
    let dir = TestDir::new();
    let cache = Cache::open(&root(&dir), &no_output()).unwrap();
    let filled = fill(&cache);
    let build_use = |cache: &Cache| {
        cache
            .entries()
            .unwrap()
            .into_iter()
            .find(|entry| entry.kind == EntryKind::Build)
            .unwrap()
            .last_use
    };
    set_accessed(&filled.library, filled.now - 50 * DAY);
    // Then `.ran` is the latest.
    assert_eq!(build_use(&cache), Some(filled.now - 20 * DAY));
    set_accessed(&filled.library, filled.now - 2 * DAY);
    assert_eq!(build_use(&cache), Some(filled.now - 2 * DAY));
}

fn script() -> Entry {
    Entry::script(&package(), &commit(OLD), &ShortHash::of(b"identity"))
}

#[test]
fn the_last_access_of_a_shared_library_is_a_use_of_its_script_entry() {
    let dir = TestDir::new();
    let cache = Cache::open(&root(&dir), &no_output()).unwrap();
    let now = SystemTime::now();
    let path = make(
        &cache,
        &script(),
        &[
            ("libfftw.so.3", "fftw"),
            ("lib/libother.so.1", "other"),
            ("lib/libdeep.so", "deep"),
            ("twiddle.o", "object"),
            ("libfftw.dylib.txt", "text"),
        ],
    );
    std::os::unix::fs::symlink("libfftw.so.3", path.join("libfftw.so")).unwrap();
    std::os::unix::fs::symlink("lib/libother.so.1", path.join("libother.so")).unwrap();
    std::os::unix::fs::symlink("missing.so", path.join("libgone.so")).unwrap();
    set_modified(&cache.use_path(&script(), Use::Compiled), now - 40 * DAY);
    set_modified(&cache.use_path(&script(), Use::Ran), now - 30 * DAY);
    set_accessed(&path.join("libfftw.so.3"), now - 20 * DAY);
    set_accessed(&path.join("lib/libother.so.1"), now - 50 * DAY);
    // Neither a library in a subdirectory nor another file counts.
    set_accessed(&path.join("lib/libdeep.so"), now);
    set_accessed(&path.join("twiddle.o"), now);
    set_accessed(&path.join("libfftw.dylib.txt"), now);
    let script_use = || {
        let entries = cache.entries().unwrap();
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert_eq!(entries[0].kind, EntryKind::Script);
        assert_eq!(entries[0].path, script().path());
        entries[0].last_use
    };
    assert_eq!(script_use(), Some(now - 20 * DAY));
    // A library that a link directly in the entry points to counts.
    set_accessed(&path.join("lib/libother.so.1"), now - 10 * DAY);
    assert_eq!(script_use(), Some(now - 10 * DAY));
    // Then `.ran` is the latest.
    set_accessed(&path.join("lib/libother.so.1"), now - 60 * DAY);
    set_accessed(&path.join("libfftw.so.3"), now - 60 * DAY);
    assert_eq!(script_use(), Some(now - 30 * DAY));
}

#[test]
fn removing_a_script_entry_removes_its_use_files_and_its_empty_directories() {
    let dir = TestDir::new();
    let cache = Cache::open(&root(&dir), &no_output()).unwrap();
    make(&cache, &script(), &[("libfftw.a", "archive")]);
    drop(cache);
    let cache = for_removal(&dir);
    let entries = cache.entries().unwrap();
    assert_eq!(entries.len(), 1, "{entries:?}");
    cache.remove(&entries).unwrap();
    assert!(!exists(&cache.use_path(&script(), Use::Compiled)));
    assert!(!exists(&cache.use_path(&script(), Use::Ran)));
    assert!(!exists(&root(&dir).join("script")));
}

#[test]
fn a_source_entry_used_only_to_check_module_clashes_counts_as_used() {
    let dir = TestDir::new();
    let cache = Cache::open(&root(&dir), &no_output()).unwrap();
    let filled = fill(&cache);
    // Checking module clashes reads the source entry and records its use,
    // without building anything.
    let before = SystemTime::now();
    cache.record_use(&source(OLD), Use::Used).unwrap();
    let entry = cache
        .entries()
        .unwrap()
        .into_iter()
        .find(|entry| entry.path == source(OLD).path())
        .unwrap();
    assert!(entry.last_use.unwrap() >= before);
    assert!(!entry.unused_for(0, SystemTime::now()));
    assert!(
        filled_entries(&filled)[0].unused_for(29, filled.now),
        "it was unused before"
    );
}

#[test]
fn unused_for_counts_whole_days() {
    let now = SystemTime::now();
    let entry = |last_use| listed(EntryKind::Source, &source(OLD), last_use, 0);
    assert!(!entry(Some(now)).unused_for(0, now));
    assert!(entry(Some(now - DAY)).unused_for(0, now));
    assert!(!entry(Some(now - 10 * DAY)).unused_for(10, now));
    assert!(entry(Some(now - 11 * DAY)).unused_for(10, now));
    assert!(!entry(None).unused_for(0, now));
}

#[test]
fn opening_an_existing_cache_does_not_create_a_missing_one() {
    let dir = TestDir::new();
    assert!(
        Cache::open_existing(&root(&dir), &no_output())
            .unwrap()
            .is_none()
    );
    assert!(
        Cache::open_for_removal(&root(&dir), &no_output())
            .unwrap()
            .is_none()
    );
    assert!(!exists(&root(&dir)));
}

#[test]
fn opening_an_existing_cache_checks_its_version() {
    let dir = TestDir::new();
    drop(Cache::open(&root(&dir), &no_output()).unwrap());
    file_access::write(&root(&dir).join("version"), "2\n").unwrap();
    let error = Cache::open_existing(&root(&dir), &no_output()).unwrap_err();
    assert!(
        matches!(&error, CacheError::WrongFormat { found, .. } if found == "2"),
        "{error:?}"
    );
}

#[test]
fn removing_every_entry_keeps_the_lock_the_version_and_locks() {
    let dir = TestDir::new();
    drop(fill(&Cache::open(&root(&dir), &no_output()).unwrap()));
    let leftover = root(&dir).join("tmp/src/x/y");
    file_access::create_dir_all(&leftover).unwrap();
    file_access::write(&leftover.join("file"), "").unwrap();
    let cache = for_removal(&dir);
    let entries = cache.entries().unwrap();
    cache.remove(&entries).unwrap();
    assert_eq!(names(&root(&dir)), ["cache.lock", "locks", "version"]);
    assert!(names(&root(&dir).join("locks")).is_empty());
    assert!(cache.entries().unwrap().is_empty());
}

#[test]
fn removing_some_entries_removes_their_use_files_and_keeps_the_rest() {
    let dir = TestDir::new();
    let filled = fill(&Cache::open(&root(&dir), &no_output()).unwrap());
    let cache = for_removal(&dir);
    let entries = filled_entries(&filled);
    // The old source entry and the build entry.
    cache.remove(&entries[..2]).unwrap();
    assert_eq!(cache.entries().unwrap(), entries[2..]);
    assert!(!exists(&cache.use_path(&source(OLD), Use::Used)));
    assert!(!exists(&cache.use_path(&build(), Use::Compiled)));
    assert!(!exists(&cache.use_path(&build(), Use::Ran)));
    assert!(exists(&cache.use_path(&source(NEW), Use::Used)));
    // Empty directories go, so the module's and the package's.
    assert!(!exists(&root(&dir).join("build")));
    assert!(!exists(&root(&dir).join("tmp")));
    assert!(names(&root(&dir).join("locks")).is_empty());
}

#[test]
fn removing_also_removes_use_files_of_missing_entries() {
    let dir = TestDir::new();
    let cache = Cache::open(&root(&dir), &no_output()).unwrap();
    make(&cache, &source(OLD), &[("file", "")]);
    let used = cache.use_path(&source(OLD), Use::Used);
    // As an interrupted removal leaves them, which first gives the read-only
    // source entry write permission back.
    file_access::add_owner_write_permission(&cache.entry_path(&source(OLD))).unwrap();
    file_access::rename(
        &cache.entry_path(&source(OLD)),
        &root(&dir).join("tmp/gone"),
    )
    .unwrap();
    drop(cache);
    let cache = for_removal(&dir);
    assert!(cache.entries().unwrap().is_empty());
    cache.remove(&[]).unwrap();
    assert!(!exists(&used));
    assert!(!exists(&root(&dir).join("src")));
}

#[test]
#[should_panic(expected = "only removed under the exclusive lock")]
fn removing_needs_the_exclusive_lock() {
    let dir = TestDir::new();
    let cache = Cache::open(&root(&dir), &no_output()).unwrap();
    let _ = cache.remove(&[]);
}

#[test]
fn opening_for_removal_waits_for_a_process_that_uses_the_cache() {
    let dir = TestDir::new();
    let cache = Cache::open(&root(&dir), &no_output()).unwrap();
    let buffer = OutputBuffer::default();
    let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
    let path = root(&dir);
    let remover = thread::spawn(move || Cache::open_for_removal(&path, &output).map(drop));
    let start = Instant::now();
    while buffer.text().is_empty() {
        assert!(start.elapsed() < Duration::from_secs(60), "it never waits");
        thread::sleep(Duration::from_millis(10));
    }
    thread::sleep(Duration::from_millis(50));
    assert!(!remover.is_finished());
    drop(cache);
    remover.join().unwrap().unwrap();
    assert_eq!(
        buffer.text(),
        "Waiting for another KnapSaC process that uses the cache\n"
    );
}

#[test]
fn giving_write_permission_back_does_not_follow_a_symbolic_link_out_of_the_entry() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let mode = |path: &Path| fs::symlink_metadata(path).unwrap().permissions().mode() & 0o777;
    let dir = TestDir::new();
    let outside = dir.dir("outside");
    fs::create_dir(outside.join("inner")).unwrap();
    fs::write(outside.join("inner/file"), "kept").unwrap();
    for path in [outside.join("inner"), outside.clone()] {
        fs::set_permissions(&path, fs::Permissions::from_mode(0o555)).unwrap();
    }
    let cache = Cache::open(&root(&dir), &no_output()).unwrap();
    let path = make(&cache, &source(OLD), &[("sub/file", "")]);
    assert_eq!(mode(&path.join("sub")) & 0o222, 0);
    drop(cache);
    // Links that were in the entry before it was made read-only, and in a
    // leftover in `tmp/`.
    file_access::add_owner_write_permission(&path).unwrap();
    file_access::add_owner_write_permission(&path.join("sub")).unwrap();
    symlink(&outside, path.join("outside")).unwrap();
    symlink(outside.join("inner"), path.join("sub/inner")).unwrap();
    file_access::remove_write_permission(&path.join("sub")).unwrap();
    file_access::remove_write_permission(&path).unwrap();
    let leftover = root(&dir).join("tmp/src/leftover");
    file_access::create_dir_all(&leftover).unwrap();
    symlink(&outside, leftover.join("outside")).unwrap();
    file_access::remove_write_permission(&leftover).unwrap();

    let cache = for_removal(&dir);
    let entries = cache.entries().unwrap();
    cache.remove(&entries).unwrap();
    assert!(!exists(&path));
    assert!(!exists(&root(&dir).join("tmp")));
    assert_eq!(mode(&outside), 0o555);
    assert_eq!(mode(&outside.join("inner")), 0o555);
    assert_eq!(
        fs::read_to_string(outside.join("inner/file")).unwrap(),
        "kept"
    );
}
