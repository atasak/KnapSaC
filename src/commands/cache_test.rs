use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use crate::cache::keys::{PackageKey, RepoKey, ShortHash};
use crate::cache::{Cache, CacheError, Entry, Use};
use crate::commands::cache::{Selection, clean, format_date, list};
use crate::file_access;
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::{Commit, ModuleName, PackageName};
use crate::output::{Output, Verbosity};
use crate::testing::{OutputBuffer, TestDir, no_output};

const COMMIT: &str = "3147391d946bb4b6c68edd901f2add6ac1f31f8c";
const DAY: Duration = Duration::from_secs(86_400);
const WARNING: &str = "  Programs that were built earlier and use them do not start when run\n  directly, until `knapsac build` or `knapsac run` builds them again.\n";

fn url() -> GitUrl {
    GitUrl::new("https://gitlab.com/sac/numerics.git").unwrap()
}

fn source() -> Entry {
    Entry::source(&RepoKey::new(&url()), &Commit::new(COMMIT).unwrap())
}

fn manifest() -> Entry {
    Entry::manifest(&RepoKey::new(&url()), &Commit::new(COMMIT).unwrap())
}

fn build() -> Entry {
    Entry::build(
        &PackageKey::new(&PackageName::new("blas").unwrap(), &url()),
        &ModuleName::new("Blas").unwrap(),
        &ShortHash::of(b"build"),
    )
}

fn root(dir: &TestDir) -> PathBuf {
    dir.path().join("cache")
}

fn set_modified(path: &Path, time: SystemTime) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(time)
        .unwrap();
}

/// A cache with a source entry of 2 KiB that was used 30 days ago, a build
/// entry of 1 byte that was compiled 5 days ago, and a manifest entry of 3
/// bytes, with their lock files, and a leftover in `tmp/`. Returns the
/// times of the two uses.
fn fill(dir: &TestDir) -> (SystemTime, SystemTime) {
    let cache = Cache::open(&root(dir), &no_output()).unwrap();
    let now = SystemTime::now();
    for (entry, contents) in [
        (source(), "x".repeat(2048)),
        (build(), "b".to_string()),
        (manifest(), "abc".to_string()),
    ] {
        cache
            .make_entry(&entry, "makes it", &no_output(), |tmp| {
                file_access::create_dir(&tmp.entry)?;
                file_access::write(&tmp.entry.join("file"), &contents)?;
                if entry == source() {
                    // A read-only directory that is not empty.
                    file_access::create_dir(&tmp.entry.join("sub"))?;
                    file_access::write(&tmp.entry.join("sub/empty"), "")?;
                }
                Ok::<(), CacheError>(())
            })
            .unwrap();
    }
    let sub = root(dir).join(source().path()).join("sub");
    assert!(read_only(&sub) && read_only(&sub.join("empty")));
    let used = now - 30 * DAY;
    let compiled = now - 5 * DAY;
    set_modified(&cache.use_path(&source(), Use::Used), used);
    set_modified(&cache.use_path(&build(), Use::Compiled), compiled);
    set_modified(&cache.use_path(&build(), Use::Ran), compiled - DAY);
    file_access::create_dir_all(&root(dir).join("tmp/src/leftover")).unwrap();
    (used, compiled)
}

fn output() -> (Output, OutputBuffer) {
    let buffer = OutputBuffer::default();
    let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
    (output, buffer)
}

const WAITING: &str = "Waiting for another KnapSaC process that uses the cache\n";

/// The messages of `clean`, without a first line that says that it waits
/// for the lock on `cache.lock`.
///
/// It can wait for a short time even when the test holds no lock: a `git`
/// that another test starts at the same time gets a copy of every open file
/// until it runs, also of a `cache.lock` that this test has just closed, and
/// the lock stays until the copy is closed.
fn messages(buffer: &OutputBuffer) -> String {
    let text = buffer.text();
    text.strip_prefix(WAITING).unwrap_or(&text).to_string()
}

/// The lines of the list for the three entries of `fill`.
fn lines(used: SystemTime, compiled: SystemTime) -> [String; 3] {
    [
        format!(
            "{}   2.0 KiB  {}\n",
            format_date(used),
            source().path().display()
        ),
        format!(
            "{}       1 B  {}\n",
            format_date(compiled),
            build().path().display()
        ),
        format!("         -       3 B  {}\n", manifest().path().display()),
    ]
}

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

fn read_only(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::symlink_metadata(path).unwrap().permissions().mode() & 0o222 == 0
}

#[test]
fn list_shows_each_entry_with_its_last_use_oldest_first_and_the_total() {
    let dir = TestDir::new();
    let (used, compiled) = fill(&dir);
    let (output, buffer) = output();
    let text = list(&root(&dir), None, &output).unwrap();
    let [source, build, manifest] = lines(used, compiled);
    assert_eq!(
        text,
        format!("{source}{build}{manifest}Total: 3 entries, 2.0 KiB\n")
    );
    assert_eq!(buffer.text(), format!("Cache: {}\n", root(&dir).display()));
}

#[test]
fn list_with_unused_days_shows_only_what_clean_would_remove() {
    let dir = TestDir::new();
    let (used, compiled) = fill(&dir);
    let [source, build, _] = lines(used, compiled);
    let text = list(&root(&dir), Some(10), &no_output()).unwrap();
    assert_eq!(text, format!("{source}Total: 1 entry, 2.0 KiB\n"));
    let text = list(&root(&dir), Some(4), &no_output()).unwrap();
    assert_eq!(text, format!("{source}{build}Total: 2 entries, 2.0 KiB\n"));
    let text = list(&root(&dir), Some(30), &no_output()).unwrap();
    assert_eq!(text, "Total: 0 entries, 0 B\n");
}

#[test]
fn list_of_a_missing_cache_is_empty_and_does_not_create_it() {
    let dir = TestDir::new();
    let (output, buffer) = output();
    assert_eq!(
        list(&root(&dir), None, &output).unwrap(),
        "Total: 0 entries, 0 B\n"
    );
    assert_eq!(buffer.text(), format!("Cache: {}\n", root(&dir).display()));
    assert!(!exists(&root(&dir)));
}

#[test]
fn clean_unused_days_removes_only_older_source_and_build_entries() {
    let dir = TestDir::new();
    fill(&dir);
    let cache_root = root(&dir);
    let (first, buffer) = output();
    let text = clean(&cache_root, Selection::UnusedDays(10), false, &first).unwrap();
    assert_eq!(text, "");
    assert_eq!(messages(&buffer), "Removed 1 entry, 2.0 KiB\n");
    assert!(!exists(&cache_root.join(source().path())));
    assert!(!exists(&cache_root.join("src")));
    assert!(exists(&cache_root.join(build().path())));
    assert!(exists(&cache_root.join(manifest().path())));
    assert!(!exists(&cache_root.join("tmp")));
    assert!(names(&cache_root.join("locks")).is_empty());

    let (output, buffer) = output();
    clean(&cache_root, Selection::UnusedDays(4), false, &output).unwrap();
    assert_eq!(
        messages(&buffer),
        format!("warning: removing 1 build of modules\n{WARNING}Removed 1 entry, 1 B\n")
    );
    assert!(!exists(&cache_root.join("build")));
    assert_eq!(
        names(&cache_root),
        ["cache.lock", "locks", "manifest", "version"]
    );
}

fn script(identity: &[u8]) -> Entry {
    Entry::script(
        &PackageKey::new(&PackageName::new("blas").unwrap(), &url()),
        &Commit::new(COMMIT).unwrap(),
        &ShortHash::of(identity),
    )
}

#[test]
fn script_entries_are_listed_removed_by_unused_days_and_counted_in_the_warning() {
    let dir = TestDir::new();
    let (used, compiled) = fill(&dir);
    let cache = Cache::open(&root(&dir), &no_output()).unwrap();
    // Two script entries of 1 byte, last used 20 days ago through `.ran`,
    // and 21 days ago through its shared library.
    let ran = SystemTime::now() - 20 * DAY;
    let loaded = ran - DAY;
    for identity in [&b"seq"[..], b"mt_pth"] {
        let entry = script(identity);
        let path = cache
            .make_entry(&entry, "makes it", &no_output(), |tmp| {
                file_access::create_dir(&tmp.entry)?;
                file_access::write(&tmp.entry.join("libfftw.so"), "s")?;
                Ok::<(), CacheError>(())
            })
            .unwrap();
        set_modified(&cache.use_path(&entry, Use::Compiled), ran - 10 * DAY);
        let (ran_file, library) = if identity == b"seq" {
            (ran, ran - 10 * DAY)
        } else {
            (ran - 10 * DAY, loaded)
        };
        set_modified(&cache.use_path(&entry, Use::Ran), ran_file);
        fs::File::options()
            .write(true)
            .open(path.join("libfftw.so"))
            .unwrap()
            .set_times(fs::FileTimes::new().set_accessed(library))
            .unwrap();
    }
    drop(cache);
    let [source_line, build_line, manifest_line] = lines(used, compiled);
    let scripts = [(&b"mt_pth"[..], loaded), (b"seq", ran)]
        .iter()
        .map(|(identity, last_use)| {
            format!(
                "{}       1 B  {}\n",
                format_date(*last_use),
                script(identity).path().display()
            )
        })
        .collect::<String>();
    assert_eq!(
        list(&root(&dir), None, &no_output()).unwrap(),
        format!("{source_line}{scripts}{build_line}{manifest_line}Total: 5 entries, 2.0 KiB\n")
    );

    let (dry_run, buffer) = output();
    clean(&root(&dir), Selection::UnusedDays(4), true, &dry_run).unwrap();
    assert_eq!(
        messages(&buffer),
        format!(
            "Cache: {}\nwarning: removing 1 build of modules and 2 outputs of build scripts\n{WARNING}",
            root(&dir).display()
        )
    );

    let (removing, buffer) = output();
    clean(&root(&dir), Selection::UnusedDays(10), false, &removing).unwrap();
    assert_eq!(
        messages(&buffer),
        format!(
            "warning: removing 2 outputs of build scripts\n{WARNING}Removed 3 entries, 2.0 KiB\n"
        )
    );
    assert!(!exists(&root(&dir).join("script")));
    assert!(exists(&root(&dir).join(build().path())));
}

#[test]
fn a_shared_library_that_a_link_reaches_keeps_its_script_entry_from_unused_days() {
    let dir = TestDir::new();
    let cache = Cache::open(&root(&dir), &no_output()).unwrap();
    let entry = script(b"seq");
    let path = cache
        .make_entry(&entry, "makes it", &no_output(), |tmp| {
            file_access::create_dir(&tmp.entry)?;
            file_access::create_dir(&tmp.entry.join("lib"))?;
            file_access::write(&tmp.entry.join("lib/libx.so.1"), "s")?;
            Ok::<(), CacheError>(())
        })
        .unwrap();
    // Only the link is directly in the entry.
    std::os::unix::fs::symlink("lib/libx.so.1", path.join("libx.so")).unwrap();
    let now = SystemTime::now();
    set_modified(&cache.use_path(&entry, Use::Compiled), now - 30 * DAY);
    set_modified(&cache.use_path(&entry, Use::Ran), now - 30 * DAY);
    let set_accessed = |time: SystemTime| {
        fs::File::options()
            .write(true)
            .open(path.join("lib/libx.so.1"))
            .unwrap()
            .set_times(fs::FileTimes::new().set_accessed(time))
            .unwrap();
    };
    // A program loaded the library 2 days ago, through the link.
    set_accessed(now - 2 * DAY);
    drop(cache);
    clean(&root(&dir), Selection::UnusedDays(10), false, &no_output()).unwrap();
    assert!(exists(&root(&dir).join(entry.path())));
    // 20 days ago, it is removed.
    set_accessed(now - 20 * DAY);
    clean(&root(&dir), Selection::UnusedDays(10), false, &no_output()).unwrap();
    assert!(!exists(&root(&dir).join(entry.path())));
}

#[test]
fn clean_all_removes_every_entry_and_keeps_the_lock_the_version_and_locks() {
    let dir = TestDir::new();
    fill(&dir);
    file_access::create_dir_all(&root(&dir).join("index")).unwrap();
    file_access::write(&root(&dir).join("index/index.toml"), "").unwrap();
    file_access::write(&root(&dir).join("locks/index.lock"), "").unwrap();
    let (output, buffer) = output();
    clean(&root(&dir), Selection::All, false, &output).unwrap();
    assert_eq!(
        messages(&buffer),
        format!("warning: removing 1 build of modules\n{WARNING}Removed 4 entries, 2.0 KiB\n")
    );
    assert_eq!(names(&root(&dir)), ["cache.lock", "locks", "version"]);
    assert!(names(&root(&dir).join("locks")).is_empty());
}

#[test]
fn clean_dry_run_shows_what_it_would_remove_and_removes_nothing() {
    let dir = TestDir::new();
    let (used, compiled) = fill(&dir);
    let before = list(&root(&dir), None, &no_output()).unwrap();
    let [source, build, _] = lines(used, compiled);
    let (output, buffer) = output();
    let text = clean(&root(&dir), Selection::UnusedDays(4), true, &output).unwrap();
    assert_eq!(text, format!("{source}{build}Total: 2 entries, 2.0 KiB\n"));
    assert_eq!(
        messages(&buffer),
        format!(
            "Cache: {}\nwarning: removing 1 build of modules\n{WARNING}",
            root(&dir).display()
        )
    );
    assert_eq!(list(&root(&dir), None, &no_output()).unwrap(), before);
    assert!(exists(&root(&dir).join("tmp/src/leftover")));
    assert!(!names(&root(&dir).join("locks")).is_empty());
}

/// Records, for each message, whether the build entry still existed when
/// it was written.
#[derive(Clone)]
struct Watcher {
    build: PathBuf,
    seen: Arc<Mutex<Vec<(String, bool)>>>,
}

impl Write for Watcher {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let text = String::from_utf8_lossy(bytes).into_owned();
        let exists = exists(&self.build);
        self.seen.lock().unwrap().push((text, exists));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_warning_about_builds_comes_before_anything_is_removed() {
    let dir = TestDir::new();
    fill(&dir);
    let watcher = Watcher {
        build: root(&dir).join(build().path()),
        seen: Arc::default(),
    };
    let output = Output::to_writer(Verbosity::Normal, false, Box::new(watcher.clone()));
    clean(&root(&dir), Selection::All, false, &output).unwrap();
    let mut seen = watcher.seen.lock().unwrap().clone();
    // See `messages`.
    seen.retain(|(text, _)| text != WAITING);
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert!(
        seen[0].0.starts_with("warning: removing 1 build"),
        "{seen:?}"
    );
    assert!(seen[0].1, "the build was removed before the warning");
    assert!(seen[1].0.starts_with("Removed"), "{seen:?}");
    assert!(!seen[1].1);
}

#[test]
fn clean_without_a_cache_does_nothing_and_succeeds() {
    let dir = TestDir::new();
    let (output, buffer) = output();
    assert_eq!(
        clean(&root(&dir), Selection::All, false, &output).unwrap(),
        ""
    );
    assert_eq!(buffer.text(), "Removed 0 entries, 0 B\n");
    assert!(!exists(&root(&dir)));
}

#[test]
fn clean_waits_for_a_process_that_holds_the_shared_lock() {
    let dir = TestDir::new();
    fill(&dir);
    let cache = Cache::open(&root(&dir), &no_output()).unwrap();
    let (output, buffer) = output();
    let cache_root = root(&dir);
    let cleaner = std::thread::spawn(move || clean(&cache_root, Selection::All, false, &output));
    let start = std::time::Instant::now();
    while buffer.text().is_empty() {
        assert!(start.elapsed() < Duration::from_secs(60), "it never waits");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(50));
    assert!(!cleaner.is_finished());
    assert!(exists(&root(&dir).join(source().path())));
    drop(cache);
    cleaner.join().unwrap().unwrap();
    assert!(
        buffer
            .text()
            .starts_with("Waiting for another KnapSaC process that uses the cache\n"),
        "{}",
        buffer.text()
    );
    assert!(!exists(&root(&dir).join(source().path())));
}

/// Every path inside `dir`, relative to it and sorted, with a `/` after a
/// directory, and the contents of each file.
fn tree(dir: &Path) -> Vec<String> {
    let mut paths = Vec::new();
    for path in file_access::read_dir(dir).unwrap() {
        let name = path.strip_prefix(dir).unwrap().display().to_string();
        let metadata = fs::symlink_metadata(&path).unwrap();
        if metadata.is_dir() {
            paths.push(format!("{name}/"));
            paths.extend(
                tree(&path)
                    .into_iter()
                    .map(|child| format!("{name}/{child}")),
            );
        } else {
            let contents = fs::read_to_string(&path).unwrap();
            paths.push(format!("{name}: {contents}"));
        }
    }
    paths
}

#[test]
fn clean_unused_days_keeps_empty_directories_inside_kept_entries() {
    let dir = TestDir::new();
    fill(&dir);
    let cache = Cache::open(&root(&dir), &no_output()).unwrap();
    // A source entry with the empty directory of a submodule, used now.
    let with_submodule = Entry::source(
        &RepoKey::new(&url()),
        &Commit::new("a4e17c3b90d25f68e1b7c4a09d3f62e85b1c7a40").unwrap(),
    );
    let with_submodule = cache
        .make_entry(&with_submodule, "makes it", &no_output(), |tmp| {
            file_access::create_dir_all(&tmp.entry.join("lib/submodule"))?;
            file_access::write(&tmp.entry.join("KnapSaC.toml"), "x")?;
            Ok::<(), CacheError>(())
        })
        .unwrap();
    drop(cache);
    // A build entry with an empty directory, compiled 5 days ago.
    let build_entry = root(&dir).join(build().path());
    file_access::create_dir_all(&build_entry.join("tree/empty")).unwrap();
    let before = (tree(&with_submodule), tree(&build_entry));
    let (output, buffer) = output();
    clean(&root(&dir), Selection::UnusedDays(10), false, &output).unwrap();
    assert_eq!(messages(&buffer), "Removed 1 entry, 2.0 KiB\n");
    assert!(!exists(&root(&dir).join(source().path())));
    assert_eq!((tree(&with_submodule), tree(&build_entry)), before);
    assert!(before.0.contains(&"lib/submodule/".to_string()));
    assert!(before.1.contains(&"tree/empty/".to_string()));
}

/// The error of a directory that is not a KnapSaC cache.
fn assert_not_a_cache(result: Result<impl std::fmt::Debug, CacheError>, root: &Path) {
    let error = result.unwrap_err();
    assert!(
        matches!(&error, CacheError::NotACache { path } if path == root),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        format!(
            "{} is not a KnapSaC cache: it has no file `version` and holds other files; set KNAPSAC_HOME to a new or empty directory",
            root.display()
        )
    );
}

#[test]
fn a_directory_without_version_that_holds_other_files_is_not_a_cache() {
    let dir = TestDir::new();
    let root = dir.dir("home");
    // As in a home directory, with paths that look like those of a cache.
    for (path, contents) in [
        ("notes.txt", "mine"),
        ("src/project/main/main.sac", "int main() { return 0; }"),
        ("tmp/draft", "draft"),
        ("locks/door.lock", ""),
        ("cache.lock", ""),
    ] {
        let path = root.join(path);
        file_access::create_dir_all(path.parent().unwrap()).unwrap();
        file_access::write(&path, contents).unwrap();
    }
    file_access::create_dir_all(&root.join("src/empty/dir")).unwrap();
    let before = tree(&root);
    assert_not_a_cache(list(&root, None, &no_output()), &root);
    assert_not_a_cache(list(&root, Some(0), &no_output()), &root);
    assert_not_a_cache(clean(&root, Selection::All, false, &no_output()), &root);
    assert_not_a_cache(clean(&root, Selection::All, true, &no_output()), &root);
    assert_not_a_cache(
        clean(&root, Selection::UnusedDays(0), false, &no_output()),
        &root,
    );
    assert_not_a_cache(Cache::open(&root, &no_output()), &root);
    assert_eq!(tree(&root), before);
}

#[test]
fn one_other_file_makes_a_directory_not_a_cache() {
    let dir = TestDir::new();
    for (name, other) in [
        ("file", "other"),
        ("in-locks", "locks/other.lock"),
        ("in-tmp", "tmp/other"),
    ] {
        let root = dir.dir(name);
        for path in ["cache.lock", "locks/version.lock", "tmp/version", other] {
            let path = root.join(path);
            file_access::create_dir_all(path.parent().unwrap()).unwrap();
            file_access::write(&path, "").unwrap();
        }
        let before = tree(&root);
        assert_not_a_cache(list(&root, None, &no_output()), &root);
        assert_not_a_cache(Cache::open(&root, &no_output()), &root);
        assert_eq!(tree(&root), before, "{name}");
    }
}

#[test]
fn list_and_clean_create_nothing_in_a_directory_that_may_become_a_cache() {
    let dir = TestDir::new();
    let empty = dir.dir("empty");
    // What creating a cache makes before `version` exists.
    let started = dir.dir("started");
    for path in ["cache.lock", "locks/version.lock", "tmp/version"] {
        let path = started.join(path);
        file_access::create_dir_all(path.parent().unwrap()).unwrap();
        file_access::write(&path, "").unwrap();
    }
    for root in [empty, started] {
        let before = tree(&root);
        let (listing, buffer) = output();
        assert_eq!(
            list(&root, None, &listing).unwrap(),
            "Total: 0 entries, 0 B\n"
        );
        assert_eq!(buffer.text(), format!("Cache: {}\n", root.display()));
        let (cleaning, buffer) = output();
        assert_eq!(clean(&root, Selection::All, false, &cleaning).unwrap(), "");
        assert_eq!(buffer.text(), "Removed 0 entries, 0 B\n");
        assert_eq!(
            clean(&root, Selection::UnusedDays(0), true, &no_output()).unwrap(),
            "Total: 0 entries, 0 B\n"
        );
        assert_eq!(tree(&root), before, "{}", root.display());

        drop(Cache::open(&root, &no_output()).unwrap());
        assert_eq!(fs::read_to_string(root.join("version")).unwrap(), "1\n");
        assert_eq!(
            list(&root, None, &no_output()).unwrap(),
            "Total: 0 entries, 0 B\n"
        );
    }
}
