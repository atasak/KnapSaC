use std::ffi::OsStr;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use crate::cache::Cache;
use crate::file_access::{self, FileAccessError};
use crate::index::{
    DEFAULT_URL, Downloaded, EntryProblem, Index, IndexError, Location, LocationError,
    PackageIndex, location,
};
use crate::manifest::identifiers::{IdentifierError, PackageName};
use crate::output::{Output, Verbosity};
use crate::testing::{FakeDownload, OutputBuffer, TestDir};

/// The example of the design.
const EXAMPLE: &str = r#"version = 1

[packages]
fft = { git = "https://gitlab.com/sac/fft.git" }
blas = { git = "https://gitlab.com/sac/numerics.git" }
lapack = { git = "https://gitlab.com/sac/numerics.git" }
"#;

/// Another valid index, to tell it from [`EXAMPLE`].
const OTHER: &str =
    "version = 1\n\n[packages]\nfft = { git = \"https://github.com/sac/fft.git\" }\n";

const URL: &str = "https://example.org/knapsac/index.toml";
const MIRROR: &str = "https://mirror.example.org/index.toml";

fn name(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

/// The URL of `package` in `index`, which must be valid.
fn git<'a>(index: &'a Index, package: &str) -> Option<&'a str> {
    index.git(&name(package)).unwrap().map(|url| url.as_str())
}

fn new(text: &str) -> Vec<Downloaded> {
    vec![Downloaded::New {
        body: text.as_bytes().to_vec(),
        etag: Some("\"e2\"".to_string()),
    }]
}

/// What a test of downloading needs: the test directory, its cache, and
/// the output, whose messages are kept.
struct Setup {
    dir: TestDir,
    cache: Cache,
    buffer: OutputBuffer,
    output: Output,
}

impl Setup {
    fn new() -> Self {
        let dir = TestDir::new();
        let buffer = OutputBuffer::default();
        let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
        let cache = Cache::open(&dir.path().join("cache"), &output).unwrap();
        Setup {
            dir,
            cache,
            buffer,
            output,
        }
    }

    /// The file `name` in `<cache>/index/`.
    fn copy_file(&self, name: &str) -> PathBuf {
        self.cache.root().join("index").join(name)
    }

    /// The contents of the file `name` in `<cache>/index/`, or `None` if it
    /// does not exist.
    fn read_copy(&self, name: &str) -> Option<String> {
        let path = self.copy_file(name);
        path.exists()
            .then(|| std::fs::read_to_string(path).unwrap())
    }

    /// Writes a copy of `text` from `url` with `etag`, written `age` ago.
    fn write_copy(&self, text: &str, url: &str, etag: Option<&str>, age: Duration) {
        let dir = self.cache.root().join("index");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.toml"), text).unwrap();
        std::fs::write(dir.join("url"), url).unwrap();
        if let Some(etag) = etag {
            std::fs::write(dir.join("etag"), etag).unwrap();
        }
        set_age(&dir.join("index.toml"), age);
    }

    /// The age of the copy, rounded to seconds.
    fn copy_age(&self) -> u64 {
        let modified = std::fs::metadata(self.copy_file("index.toml"))
            .unwrap()
            .modified()
            .unwrap();
        SystemTime::now()
            .duration_since(modified)
            .unwrap()
            .as_secs()
    }

    /// The index at `url`, downloaded with `fake`.
    fn index(&self, url: &str, fake: &FakeDownload) -> PackageIndex {
        PackageIndex::new(Ok(Location::Url(url.to_string())), Box::new(fake.clone()))
    }

    fn get<'a>(&self, index: &'a PackageIndex) -> Result<&'a Index, IndexError> {
        index.get(&self.cache, &self.output)
    }
}

fn set_age(path: &Path, age: Duration) {
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now() - age)
        .unwrap();
}

const DAY: Duration = Duration::from_secs(86400);

/// A request without an `ETag`.
fn request(url: &str) -> (String, Option<String>) {
    (url.to_string(), None)
}

/// A request with the `ETag` `etag`.
fn conditional(url: &str, etag: &str) -> (String, Option<String>) {
    (url.to_string(), Some(etag.to_string()))
}

#[test]
fn the_example_of_the_design_is_read() {
    let index = Index::parse(EXAMPLE, "index.toml").unwrap();
    assert_eq!(git(&index, "fft"), Some("https://gitlab.com/sac/fft.git"));
    assert_eq!(
        git(&index, "blas"),
        Some("https://gitlab.com/sac/numerics.git")
    );
    assert_eq!(
        git(&index, "lapack"),
        Some("https://gitlab.com/sac/numerics.git")
    );
    assert_eq!(git(&index, "matrix"), None);
}

#[test]
fn unknown_fields_are_ignored() {
    let text = "version = 1\nmirrors = [\"x\"]\n\n[packages]\nfft = { git = \"https://gitlab.com/sac/fft.git\", owner = \"sac\" }\n\n[packages.blas]\ngit = \"https://gitlab.com/sac/numerics.git\"\nchecksum = 3\n\n[signatures]\nkey = 1\n";
    let index = Index::parse(text, "index.toml").unwrap();
    assert_eq!(git(&index, "fft"), Some("https://gitlab.com/sac/fft.git"));
    assert_eq!(
        git(&index, "blas"),
        Some("https://gitlab.com/sac/numerics.git")
    );
}

/// The problem of the entry `package` in `text`, after checking the error.
fn entry_problem(text: &str, package: &str) -> EntryProblem {
    let index = Index::parse(text, "index.toml").unwrap();
    match index.git(&name(package)).unwrap_err() {
        IndexError::InvalidEntry {
            name: found,
            problem,
        } => {
            assert_eq!(found, name(package));
            problem
        }
        other => panic!("not an invalid entry: {other:?}"),
    }
}

#[test]
fn invalid_entries_are_skipped_and_an_error_only_when_asked_for() {
    let text = "version = 1\n\n[packages]\nexec = { git = \"https://gitlab.com/sac/exec.git\" }\nfft = { source = \"https://gitlab.com/sac/fft.git\" }\nblas = { git = 3 }\nlapack = \"https://gitlab.com/sac/numerics.git\"\nlinalg = { git = \"ext::sh -c x\" }\nTensor = { git = \"https://gitlab.com/sac/tensor.git\" }\nmatrix = { git = \"https://gitlab.com/sac/matrix.git\" }\n";
    let index = Index::parse(text, "index.toml").unwrap();
    // The valid entry is read.
    assert_eq!(
        git(&index, "matrix"),
        Some("https://gitlab.com/sac/matrix.git")
    );
    // `exec` is skipped. No dependency can ask for it, because it is not a
    // valid name, and a name that breaks the rules is never looked up.
    assert!(matches!(
        PackageName::new("exec"),
        Err(IdentifierError::Exec)
    ));
    let problem = entry_problem(text, "fft");
    assert_eq!(problem, EntryProblem::NoGit);
    let error = Index::parse(text, "index.toml")
        .unwrap()
        .git(&name("fft"))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "the index entry for fft is invalid: it has no `git`"
    );
    assert_eq!(
        entry_problem(text, "blas"),
        EntryProblem::GitNotAString("an integer")
    );
    assert_eq!(
        entry_problem(text, "lapack"),
        EntryProblem::NotATable("a string")
    );
    assert!(matches!(
        entry_problem(text, "linalg"),
        EntryProblem::RefusedUrl(_)
    ));
}

/// The error of reading `text`.
fn parse_error(text: &str) -> IndexError {
    Index::parse(text, "https://example.org/index.toml").unwrap_err()
}

#[test]
fn an_invalid_index_is_an_error() {
    for (text, problem) in [
        ("version = ", "it is not valid TOML"),
        ("[packages]\n", "it has no `version`"),
        (
            "version = \"1\"\n[packages]\n",
            "its `version` must be an integer, not a string",
        ),
        ("version = 1\n", "it has no `[packages]`"),
        (
            "version = 1\npackages = 3\n",
            "its `packages` must be a table, not an integer",
        ),
    ] {
        let error = parse_error(text);
        let IndexError::Invalid {
            location,
            problem: found,
        } = &error
        else {
            panic!("{text}: {error:?}");
        };
        assert_eq!(location, "https://example.org/index.toml");
        assert!(found.starts_with(problem), "{text}: {found}");
        assert!(
            error
                .to_string()
                .starts_with("the package index https://example.org/index.toml is invalid: "),
            "{error}"
        );
    }
}

#[test]
fn an_index_with_another_version_is_an_error() {
    let error = parse_error("version = 2\n\n[packages.fft]\nregistry = \"x\"\n");
    assert!(
        matches!(&error, IndexError::OtherFormat { found: 2, .. }),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "the package index https://example.org/index.toml has the format 2 instead of 1, so it needs a newer version of KnapSaC"
    );
    // The version is checked before `[packages]`.
    assert!(matches!(
        parse_error("version = 2\n"),
        IndexError::OtherFormat { found: 2, .. }
    ));
}

#[test]
fn a_new_index_replaces_the_copy_then_its_url_then_its_etag() {
    let setup = Setup::new();
    setup.write_copy(EXAMPLE, URL, Some("\"e1\""), DAY);
    let fake = FakeDownload::new(new(OTHER));
    let index = setup.index(URL, &fake);
    let read = setup.get(&index).unwrap();
    assert_eq!(git(read, "fft"), Some("https://github.com/sac/fft.git"));
    assert_eq!(fake.requests(), [conditional(URL, "\"e1\"")]);
    assert_eq!(setup.read_copy("index.toml").as_deref(), Some(OTHER));
    assert_eq!(setup.read_copy("url").as_deref(), Some(URL));
    assert_eq!(setup.read_copy("etag").as_deref(), Some("\"e2\""));
    // Each was written through `tmp/`, and nothing is left there.
    let tmp = setup.cache.root().join("tmp/index");
    assert_eq!(std::fs::read_dir(tmp).unwrap().count(), 0);
    assert_eq!(setup.buffer.text(), "");
}

#[test]
fn without_a_copy_the_index_is_downloaded_and_kept() {
    let setup = Setup::new();
    let fake = FakeDownload::new(new(EXAMPLE));
    let index = setup.index(URL, &fake);
    assert_eq!(
        git(setup.get(&index).unwrap(), "blas"),
        Some("https://gitlab.com/sac/numerics.git")
    );
    assert_eq!(fake.requests(), [request(URL)]);
    assert_eq!(setup.read_copy("index.toml").as_deref(), Some(EXAMPLE));
    assert_eq!(setup.read_copy("url").as_deref(), Some(URL));
    assert_eq!(setup.read_copy("etag").as_deref(), Some("\"e2\""));
}

#[test]
fn an_unchanged_index_is_not_downloaded_again_and_its_copy_is_touched() {
    let setup = Setup::new();
    setup.write_copy(EXAMPLE, URL, Some("\"e1\""), DAY);
    let fake = FakeDownload::new(vec![Downloaded::NotModified]);
    let index = setup.index(URL, &fake);
    assert_eq!(
        git(setup.get(&index).unwrap(), "fft"),
        Some("https://gitlab.com/sac/fft.git")
    );
    // The fake got the `ETag` of the copy.
    assert_eq!(fake.requests(), [conditional(URL, "\"e1\"")]);
    assert!(setup.copy_age() < 60, "{}", setup.copy_age());
    assert_eq!(setup.read_copy("index.toml").as_deref(), Some(EXAMPLE));
    assert_eq!(setup.read_copy("etag").as_deref(), Some("\"e1\""));
    assert_eq!(setup.buffer.text(), "");
}

#[test]
fn the_index_is_requested_at_most_once_per_command() {
    let setup = Setup::new();
    let fake = FakeDownload::new(new(EXAMPLE));
    let index = setup.index(URL, &fake);
    let first = setup.get(&index).unwrap() as *const Index;
    let second = setup.get(&index).unwrap() as *const Index;
    assert_eq!(first, second);
    assert_eq!(fake.requests(), [request(URL)]);
    // So does a file, which is read once: removing it after the first read
    // changes nothing.
    let file = setup.dir.file("index.toml", EXAMPLE);
    let index = PackageIndex::new(Ok(Location::File(file.clone())), Box::new(fake.clone()));
    setup.get(&index).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(
        git(setup.get(&index).unwrap(), "fft"),
        Some("https://gitlab.com/sac/fft.git")
    );
}

#[test]
fn the_copy_is_used_with_a_warning_when_the_server_cannot_be_reached() {
    let setup = Setup::new();
    setup.write_copy(
        EXAMPLE,
        URL,
        Some("\"e1\""),
        3 * DAY + Duration::from_secs(60),
    );
    let fake = FakeDownload::new(vec![Downloaded::Failed("connection refused".to_string())]);
    let index = setup.index(URL, &fake);
    assert_eq!(
        git(setup.get(&index).unwrap(), "fft"),
        Some("https://gitlab.com/sac/fft.git")
    );
    assert_eq!(fake.requests(), [conditional(URL, "\"e1\"")]);
    assert_eq!(
        setup.buffer.text(),
        format!(
            "warning: cannot download the package index {URL}: connection refused\n  Using the copy from 3 days ago.\n"
        )
    );
    // The copy is not touched, so that its age stays the time of the last
    // check.
    assert!(setup.copy_age() >= 3 * 86400);
}

#[test]
fn the_age_of_the_copy_is_said_in_words() {
    for (age, words) in [
        (Duration::from_secs(5), "less than a minute"),
        (Duration::from_secs(60), "1 minute"),
        (Duration::from_secs(150), "2 minutes"),
        (Duration::from_secs(3600), "1 hour"),
        (Duration::from_secs(5 * 3600 + 59), "5 hours"),
        (DAY, "1 day"),
        (40 * DAY, "40 days"),
    ] {
        let setup = Setup::new();
        setup.write_copy(EXAMPLE, URL, None, age);
        let fake = FakeDownload::new(vec![Downloaded::Failed("timeout".to_string())]);
        setup.get(&setup.index(URL, &fake)).unwrap();
        assert!(
            setup
                .buffer
                .text()
                .ends_with(&format!("  Using the copy from {words} ago.\n")),
            "{age:?}: {}",
            setup.buffer.text()
        );
    }
}

#[test]
fn a_missing_index_without_a_copy_is_an_error() {
    let setup = Setup::new();
    let fake = FakeDownload::new(vec![Downloaded::Failed(
        "the server answered 404 Not Found".to_string(),
    )]);
    let index = setup.index(URL, &fake);
    let error = setup.get(&index).unwrap_err();
    assert!(
        matches!(&error, IndexError::Unreachable { url, .. } if url == URL),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        format!("cannot download the package index {URL}: the server answered 404 Not Found")
    );
    assert_eq!(setup.read_copy("index.toml"), None);
    assert_eq!(setup.read_copy("url"), None);
}

#[test]
fn another_url_sends_no_etag_does_not_fall_back_to_the_copy_and_replaces_it() {
    let setup = Setup::new();
    setup.write_copy(EXAMPLE, URL, Some("\"e1\""), DAY);

    // The mirror cannot be reached: the copy of the other URL is not used.
    let fake = FakeDownload::new(vec![Downloaded::Failed("timeout".to_string())]);
    let index = setup.index(MIRROR, &fake);
    let error = setup.get(&index).unwrap_err();
    assert!(
        matches!(&error, IndexError::Unreachable { url, .. } if url == MIRROR),
        "{error:?}"
    );
    assert_eq!(fake.requests(), [request(MIRROR)]);
    assert_eq!(setup.read_copy("url").as_deref(), Some(URL));
    assert_eq!(setup.buffer.text(), "");

    // The mirror's index replaces the copy, its URL and its `ETag`.
    let fake = FakeDownload::new(new(OTHER));
    let index = setup.index(MIRROR, &fake);
    assert_eq!(
        git(setup.get(&index).unwrap(), "fft"),
        Some("https://github.com/sac/fft.git")
    );
    assert_eq!(fake.requests(), [request(MIRROR)]);
    assert_eq!(setup.read_copy("index.toml").as_deref(), Some(OTHER));
    assert_eq!(setup.read_copy("url").as_deref(), Some(MIRROR));
    assert_eq!(setup.read_copy("etag").as_deref(), Some("\"e2\""));

    // A copy without `url` counts as no copy either.
    std::fs::remove_file(setup.copy_file("url")).unwrap();
    let fake = FakeDownload::new(vec![Downloaded::Failed("timeout".to_string())]);
    let index = setup.index(MIRROR, &fake);
    assert!(matches!(
        setup.get(&index).unwrap_err(),
        IndexError::Unreachable { .. }
    ));
    assert_eq!(fake.requests(), [request(MIRROR)]);
}

#[test]
fn an_interrupted_copy_of_another_url_is_never_the_fallback_of_the_old_one() {
    let setup = Setup::new();
    setup.write_copy(EXAMPLE, URL, Some("\"e1\""), DAY);
    // Writing `url` fails, after the mirror's index replaced the copy, as
    // if KnapSaC was interrupted there.
    let tmp_url = setup.cache.root().join("tmp/index/url");
    std::fs::create_dir_all(tmp_url.join("in-the-way")).unwrap();
    let fake = FakeDownload::new(new(OTHER));
    let error = setup.get(&setup.index(MIRROR, &fake)).unwrap_err();
    assert!(matches!(error, IndexError::FileAccess(_)), "{error:?}");
    assert_eq!(setup.read_copy("index.toml").as_deref(), Some(OTHER));
    assert_eq!(setup.read_copy("url"), None);
    assert_eq!(setup.read_copy("etag"), None);
    std::fs::remove_dir_all(&tmp_url).unwrap();

    // The old URL cannot be reached: the mirror's index is not used as its
    // copy, and no `ETag` is sent.
    let fake = FakeDownload::new(vec![Downloaded::Failed("timeout".to_string())]);
    let error = setup.get(&setup.index(URL, &fake)).unwrap_err();
    assert!(
        matches!(&error, IndexError::Unreachable { url, .. } if url == URL),
        "{error:?}"
    );
    assert_eq!(fake.requests(), [request(URL)]);
    // Another test that starts a process while the lock is taken can make
    // it wait briefly, so only the warning is checked.
    assert!(
        !setup.buffer.text().contains("warning"),
        "{}",
        setup.buffer.text()
    );
}

/// An index with a package in a repository on this machine, `fft`, one
/// with a `file://` URL, `blas`, and a remote one, `matrix`.
const LOCAL: &str = "version = 1\n\n[packages]\nfft = { git = \"/srv/git/fft\" }\nblas = { git = \"file:///srv/git/blas\" }\nmatrix = { git = \"https://gitlab.com/sac/matrix.git\" }\n";

/// The message of the error that `index` gives for `package`.
fn entry_error(index: &Index, package: &str) -> String {
    let error = index.git(&name(package)).unwrap_err();
    assert!(
        matches!(
            &error,
            IndexError::InvalidEntry {
                problem: EntryProblem::LocalRepository(_),
                ..
            }
        ),
        "{error:?}"
    );
    error.to_string()
}

#[test]
fn an_index_from_a_url_names_only_remote_repositories() {
    let setup = Setup::new();
    let fake = FakeDownload::new(new(LOCAL));
    let index = setup.index(URL, &fake);
    let read = setup.get(&index).unwrap();
    // The local entries are only an error when their names are asked for.
    assert_eq!(
        git(read, "matrix"),
        Some("https://gitlab.com/sac/matrix.git")
    );
    assert_eq!(
        entry_error(read, "fft"),
        "the index entry for fft is invalid: an index from a URL names only remote repositories, not /srv/git/fft"
    );
    assert_eq!(
        entry_error(read, "blas"),
        "the index entry for blas is invalid: an index from a URL names only remote repositories, not file:///srv/git/blas"
    );

    // So does its copy, when the server cannot be reached.
    let fake = FakeDownload::new(vec![Downloaded::Failed("timeout".to_string())]);
    let index = setup.index(URL, &fake);
    let read = setup.get(&index).unwrap();
    entry_error(read, "fft");
    assert_eq!(
        git(read, "matrix"),
        Some("https://gitlab.com/sac/matrix.git")
    );

    // The same entries are accepted from a file.
    let file = setup.dir.file("index.toml", LOCAL);
    let index = PackageIndex::new(Ok(Location::File(file)), Box::new(FakeDownload::default()));
    let read = setup.get(&index).unwrap();
    assert_eq!(git(read, "fft"), Some("/srv/git/fft"));
    assert_eq!(git(read, "blas"), Some("file:///srv/git/blas"));
}

#[test]
fn waiting_for_the_lock_of_the_index_is_said_once() {
    let setup = Setup::new();
    let lock_path = setup.cache.root().join("locks/index.lock");
    std::fs::create_dir_all(lock_path.parent().unwrap()).unwrap();
    let held = file_access::open_lock_file(&lock_path).unwrap();
    held.lock().unwrap();
    let root = setup.cache.root().to_path_buf();
    let buffer = OutputBuffer::default();
    let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
    let fake = FakeDownload::new(new(EXAMPLE));
    let downloader = {
        let fake = fake.clone();
        thread::spawn(move || {
            let cache = Cache::open(&root, &output).unwrap();
            let index = PackageIndex::new(Ok(Location::Url(URL.to_string())), Box::new(fake));
            index
                .get(&cache, &output)
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    };
    let start = Instant::now();
    while buffer.text().is_empty() {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "it does not wait"
        );
        thread::sleep(Duration::from_millis(10));
    }
    // It downloads nothing while it waits.
    assert!(!downloader.is_finished());
    assert_eq!(fake.requests(), []);
    held.unlock().unwrap();
    downloader.join().unwrap().unwrap();
    assert_eq!(fake.requests(), [request(URL)]);
    assert_eq!(
        buffer.text(),
        "Waiting for another KnapSaC process that downloads the package index\n"
    );
}

#[test]
fn the_etag_of_another_url_is_removed_when_the_new_one_has_none() {
    let setup = Setup::new();
    setup.write_copy(EXAMPLE, URL, Some("\"e1\""), DAY);
    let fake = FakeDownload::new(vec![Downloaded::New {
        body: OTHER.as_bytes().to_vec(),
        etag: None,
    }]);
    setup.get(&setup.index(MIRROR, &fake)).unwrap();
    assert_eq!(setup.read_copy("url").as_deref(), Some(MIRROR));
    assert_eq!(setup.read_copy("etag"), None);
}

#[test]
fn a_response_without_an_etag_removes_etag() {
    let setup = Setup::new();
    setup.write_copy(EXAMPLE, URL, Some("\"e1\""), DAY);
    let fake = FakeDownload::new(vec![Downloaded::New {
        body: OTHER.as_bytes().to_vec(),
        etag: None,
    }]);
    setup.get(&setup.index(URL, &fake)).unwrap();
    assert_eq!(setup.read_copy("index.toml").as_deref(), Some(OTHER));
    assert_eq!(setup.read_copy("url").as_deref(), Some(URL));
    assert_eq!(setup.read_copy("etag"), None);
    // The next request sends no `ETag`.
    let fake = FakeDownload::new(vec![Downloaded::NotModified]);
    let index = setup.index(URL, &fake);
    let read = setup.get(&index).unwrap();
    assert_eq!(fake.requests(), [request(URL)]);
    // A `304` to a request without an `ETag` still finds the copy.
    assert_eq!(git(read, "fft"), Some("https://github.com/sac/fft.git"));
}

#[test]
fn an_invalid_download_leaves_the_copy_and_uses_it_with_a_warning() {
    for body in [
        "version = 1\n".as_bytes().to_vec(),
        "version = 2\n[packages]\n".as_bytes().to_vec(),
        b"\xff\xfe".to_vec(),
    ] {
        let setup = Setup::new();
        setup.write_copy(EXAMPLE, URL, Some("\"e1\""), 2 * DAY);
        let fake = FakeDownload::new(vec![Downloaded::New {
            body,
            etag: Some("\"e2\"".to_string()),
        }]);
        let index = setup.index(URL, &fake);
        assert_eq!(
            git(setup.get(&index).unwrap(), "fft"),
            Some("https://gitlab.com/sac/fft.git")
        );
        assert_eq!(setup.read_copy("index.toml").as_deref(), Some(EXAMPLE));
        assert_eq!(setup.read_copy("url").as_deref(), Some(URL));
        assert_eq!(setup.read_copy("etag").as_deref(), Some("\"e1\""));
        let text = setup.buffer.text();
        assert!(
            text.starts_with(&format!(
                "warning: cannot download the package index {URL}: the download cannot be read: the package index {URL} "
            )),
            "{text}"
        );
        assert!(
            text.ends_with("\n  Using the copy from 2 days ago.\n"),
            "{text}"
        );
    }
}

#[test]
fn an_invalid_download_without_a_copy_is_its_error() {
    let setup = Setup::new();
    let fake = FakeDownload::new(new("version = 1\n"));
    let error = setup.get(&setup.index(URL, &fake)).unwrap_err();
    assert!(
        matches!(&error, IndexError::Invalid { location, .. } if location == URL),
        "{error:?}"
    );
    assert_eq!(setup.read_copy("index.toml"), None);
}

#[test]
fn a_file_neither_reads_nor_writes_the_copy() {
    let setup = Setup::new();
    // A copy whose `url` is the file's path is still not used.
    let file = setup.dir.join("index.toml");
    setup.write_copy(EXAMPLE, &file.display().to_string(), Some("\"e1\""), DAY);
    let fake = FakeDownload::default();
    let index = PackageIndex::new(Ok(Location::File(file.clone())), Box::new(fake.clone()));
    let error = setup.get(&index).unwrap_err();
    assert!(
        matches!(&error, IndexError::FileAccess(FileAccessError::Io { path, .. }) if *path == file),
        "{error:?}"
    );
    std::fs::write(&file, OTHER).unwrap();
    let index = PackageIndex::new(Ok(Location::File(file.clone())), Box::new(fake.clone()));
    assert_eq!(
        git(setup.get(&index).unwrap(), "fft"),
        Some("https://github.com/sac/fft.git")
    );
    assert_eq!(fake.requests(), []);
    assert_eq!(setup.read_copy("index.toml").as_deref(), Some(EXAMPLE));
    assert_eq!(setup.read_copy("etag").as_deref(), Some("\"e1\""));
    // Not even the lock is taken.
    assert!(!setup.cache.root().join("locks/index.lock").exists());
    // An invalid file names itself.
    std::fs::write(&file, "version = 1\n").unwrap();
    let index = PackageIndex::new(Ok(Location::File(file.clone())), Box::new(fake));
    let error = setup.get(&index).unwrap_err();
    assert!(
        matches!(&error, IndexError::Invalid { location, .. } if *location == file.display().to_string()),
        "{error:?}"
    );
}

#[test]
fn the_location_comes_from_knapsac_index() {
    assert_eq!(
        location(Some(OsStr::new("/srv/knapsac/index.toml"))),
        Ok(Location::File(PathBuf::from("/srv/knapsac/index.toml")))
    );
    assert_eq!(
        location(Some(OsStr::new("index.toml"))),
        Err(LocationError::NotAbsolute {
            path: PathBuf::from("index.toml")
        })
    );
    assert_eq!(
        location(Some(OsStr::new("./index.toml"))),
        Err(LocationError::NotAbsolute {
            path: PathBuf::from("./index.toml")
        })
    );
    assert_eq!(
        location(Some(OsStr::new("http://example.org/index.toml"))),
        Err(LocationError::NotHttps {
            url: "http://example.org/index.toml".to_string()
        })
    );
    // This build has no default and refuses a URL.
    assert_eq!(location(None), Err(LocationError::Missing));
    assert_eq!(
        location(Some(OsStr::new(URL))),
        Err(LocationError::OnlyLocal {
            url: URL.to_string()
        })
    );
    assert!(DEFAULT_URL.starts_with("https://"));
}

#[test]
fn an_error_of_the_location_is_only_given_when_the_index_is_needed() {
    let setup = Setup::new();
    let fake = FakeDownload::default();
    let index = PackageIndex::new(
        location(Some(OsStr::new("index.toml"))),
        Box::new(fake.clone()),
    );
    let error = setup.get(&index).unwrap_err();
    assert!(
        matches!(
            &error,
            IndexError::Location(LocationError::NotAbsolute { .. })
        ),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "KNAPSAC_INDEX is `index.toml`, which is not an absolute path"
    );
    // Each time.
    assert!(setup.get(&index).is_err());
    assert_eq!(fake.requests(), []);
    assert!(!setup.cache.root().join("index").exists());
}
