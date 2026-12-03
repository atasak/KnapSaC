use std::cell::Cell;
use std::path::{Path, PathBuf};

use crate::cache::Cache;
use crate::file_access::git::git_command;
use crate::git::{Git, run_git};
use crate::manifest::configuration::Configuration;
use crate::manifest::identifiers::PackageName;
use crate::manifest::lock_file::{LockFile, PackageKind, Reference, Repository};
use crate::output::{Output, Verbosity};
use crate::project::ProjectLock;
use crate::resolution::ResolutionError;
use crate::resolution::locking::lock_versions;
use crate::testing::{OutputBuffer, TestDir};

fn name(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

/// A `KnapSaC.toml` of the package `name` with a library, whose
/// `[dependencies]` are `dependencies`, one per line.
fn toml(name: &str, dependencies: &[String]) -> String {
    format!(
        "[package]\nname = \"{name}\"\n\n[library]\ndirs = \"src\"\n\n[dependencies]\n{}",
        dependencies
            .iter()
            .map(|line| format!("{line}\n"))
            .collect::<String>()
    )
}

/// A dependency on `name` from the repository `remote` with the requirement
/// `requirement`.
fn requires(name: &str, remote: &Path, requirement: &str) -> String {
    format!(
        "{name} = {{ git = \"{}\", version = \"{requirement}\" }}",
        remote.display()
    )
}

/// Creates a bare remote that allows fetches with a filter, with one empty
/// commit.
fn remote(dir: &TestDir, name: &str) -> PathBuf {
    let remote = dir.bare_remote(name, &[]);
    run_git(git_command().arg("--git-dir").arg(&remote).args([
        "config",
        "uploadpack.allowFilter",
        "true",
    ]))
    .unwrap();
    remote
}

/// Commits the `KnapSaC.toml` of `name` with `dependencies` on top of
/// `remote`, and tags it `v<version>`.
fn release(dir: &TestDir, remote: &Path, name: &str, version: &str, dependencies: &[String]) {
    dir.new_commit(remote, &[("KnapSaC.toml", &toml(name, dependencies))]);
    dir.tag(remote, &format!("v{version}"), false);
}

/// What a test needs: the test directory with the project `matrix` in
/// `matrix`, and the output, whose messages are kept.
struct Setup {
    dir: TestDir,
    buffer: OutputBuffer,
    /// How much of the messages [`Setup::messages`] gave.
    seen: Cell<usize>,
    output: Output,
}

impl Setup {
    fn new() -> Self {
        let buffer = OutputBuffer::default();
        let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
        let dir = TestDir::new();
        dir.dir("matrix");
        Setup {
            dir,
            buffer,
            seen: Cell::new(0),
            output,
        }
    }

    fn project_dir(&self) -> PathBuf {
        self.dir.path().join("matrix")
    }

    fn lock_path(&self) -> PathBuf {
        self.project_dir().join("KnapSaC.lock")
    }

    /// Writes the project `matrix` with `dependencies`, and gives the
    /// versions of its build, with `--locked` if `locked`.
    fn lock(&self, dependencies: &[String], locked: bool) -> Result<LockFile, ResolutionError> {
        let file = self.project_dir().join("KnapSaC.toml");
        let text = toml("matrix", dependencies);
        std::fs::write(&file, &text).unwrap();
        let project = Configuration::parse(&text, &file).unwrap().package.unwrap();
        let project_lock = ProjectLock::take(&self.project_dir(), &self.output).unwrap();
        let git = Git::new(&self.output);
        let cache = Cache::open(&self.dir.path().join("cache"), &self.output).unwrap();
        lock_versions(&project_lock, &project, locked, &git, &cache, &self.output)
    }

    /// The text of `KnapSaC.lock`.
    fn lock_text(&self) -> String {
        std::fs::read_to_string(self.lock_path()).unwrap()
    }

    /// Changes `KnapSaC.lock` by hand: replaces `from`, which must be in it,
    /// with `to`.
    fn edit_lock(&self, from: &str, to: &str) {
        let text = self.lock_text();
        assert!(text.contains(from), "{from:?} is not in {text}");
        std::fs::write(self.lock_path(), text.replacen(from, to, 1)).unwrap();
    }

    /// The messages since the last call, without the line that says that a
    /// lock is waited for.
    ///
    /// Another test that starts `git` at the moment a lock is taken can make
    /// it wait briefly: the new process holds a copy of every open file,
    /// with its lock, until it runs `git`, which closes them.
    fn messages(&self) -> String {
        let text = self.buffer.text();
        let new: String = text[self.seen.get()..]
            .lines()
            .filter(|line| !line.starts_with("Waiting for another KnapSaC process"))
            .map(|line| format!("{line}\n"))
            .collect();
        self.seen.set(text.len());
        new
    }
}

/// The locked package `name` from Git.
fn repository<'a>(lock: &'a LockFile, package: &str) -> &'a Repository {
    match &lock.packages[&name(package)].kind {
        PackageKind::Repository(repository) => repository,
        other => panic!("{package} is not from Git: {other:?}"),
    }
}

/// The locked version of `name`.
fn locked_version(lock: &LockFile, package: &str) -> String {
    match &repository(lock, package).reference {
        Reference::Version { version, .. } => version.to_string(),
        other => panic!("{package} has no version: {other:?}"),
    }
}

/// Checks that `result` is the error of `--locked` for a lock file that does
/// not fit, because of `reason`.
fn assert_locked_does_not_fit(result: Result<LockFile, ResolutionError>, reason: &str) {
    let error = result.unwrap_err();
    assert!(
        matches!(error, ResolutionError::LockedDoesNotFit { .. }),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "KnapSaC.lock no longer fits, and --locked does not allow changing it"
    );
    assert_eq!(
        error.details(),
        [
            reason,
            "Run `knapsac build` without --locked, and add KnapSaC.lock to Git."
        ]
    );
}

#[test]
fn a_new_version_does_not_change_the_lock_file_by_itself() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    let project = [requires("fft", &fft, "1")];
    let first = setup.lock(&project, false).unwrap();
    assert_eq!(locked_version(&first, "fft"), "1.0.0");
    assert_eq!(setup.messages(), "Adding fft v1.0.0\n");
    assert_eq!(
        LockFile::read(&setup.lock_path()).unwrap(),
        Some(first.clone())
    );
    let text = setup.lock_text();

    release(&setup.dir, &fft, "fft", "1.1.0", &[]);
    assert_eq!(setup.lock(&project, false).unwrap(), first);
    assert_eq!(setup.lock(&project, true).unwrap(), first);
    assert_eq!(setup.lock_text(), text);
    assert_eq!(setup.messages(), "");
}

#[test]
fn a_changed_requirement_changes_only_the_packages_that_no_longer_fit() {
    let setup = Setup::new();
    let (blas, fft) = (remote(&setup.dir, "blas"), remote(&setup.dir, "fft"));
    release(&setup.dir, &blas, "blas", "1.0.0", &[]);
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    setup
        .lock(
            &[requires("blas", &blas, "1"), requires("fft", &fft, "1")],
            false,
        )
        .unwrap();
    setup.messages();
    release(&setup.dir, &blas, "blas", "1.1.0", &[]);
    release(&setup.dir, &fft, "fft", "1.1.0", &[]);

    let project = [requires("blas", &blas, "1"), requires("fft", &fft, "1.1")];
    let lock = setup.lock(&project, false).unwrap();
    assert_eq!(locked_version(&lock, "blas"), "1.0.0");
    assert_eq!(locked_version(&lock, "fft"), "1.1.0");
    assert_eq!(setup.messages(), "Updating fft v1.0.0 -> v1.1.0\n");
    assert_eq!(LockFile::read(&setup.lock_path()).unwrap(), Some(lock));
}

#[test]
fn an_unused_package_is_removed() {
    let setup = Setup::new();
    let (blas, fft) = (remote(&setup.dir, "blas"), remote(&setup.dir, "fft"));
    release(&setup.dir, &blas, "blas", "1.0.0", &[]);
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    setup
        .lock(
            &[requires("blas", &blas, "1"), requires("fft", &fft, "1")],
            false,
        )
        .unwrap();
    setup.messages();

    let project = [requires("fft", &fft, "1")];
    assert_locked_does_not_fit(
        setup.lock(&project, true),
        "the dependencies of matrix in KnapSaC.lock are not those that its KnapSaC.toml declares",
    );
    let lock = setup.lock(&project, false).unwrap();
    assert!(!lock.packages.contains_key(&name("blas")), "{lock:?}");
    assert_eq!(setup.messages(), "Removing blas v1.0.0\n");
    assert_eq!(LockFile::read(&setup.lock_path()).unwrap(), Some(lock));
}

#[test]
fn a_locked_failure_writes_nothing() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    release(&setup.dir, &fft, "fft", "2.0.0", &[]);
    setup.lock(&[requires("fft", &fft, "1")], false).unwrap();
    let text = setup.lock_text();

    assert_locked_does_not_fit(
        setup.lock(&[requires("fft", &fft, "2")], true),
        "matrix requires fft ^2, but KnapSaC.lock has fft 1.0.0",
    );
    assert_eq!(setup.lock_text(), text);
}

#[test]
fn locked_without_a_lock_file_is_an_error() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    let error = setup.lock(&[requires("fft", &fft, "1")], true).unwrap_err();
    assert!(matches!(error, ResolutionError::NoLockFile), "{error:?}");
    assert_eq!(
        error.to_string(),
        "there is no KnapSaC.lock, and --locked does not allow writing one"
    );
    assert_eq!(
        error.details(),
        ["Run `knapsac build` without --locked, and add KnapSaC.lock to Git."]
    );
    assert!(!setup.lock_path().exists());
}

/// A repository with the packages `blas` and `lapack` in `libs/`, whose
/// version 1.0.0 of `blas` is tagged.
fn numerics(setup: &Setup) -> PathBuf {
    let numerics = remote(&setup.dir, "numerics");
    setup.dir.new_commit(
        &numerics,
        &[
            (
                "KnapSaC.toml",
                "[packages]\nblas = \"libs/blas\"\nlapack = \"libs/lapack\"\n",
            ),
            ("libs/blas/KnapSaC.toml", &toml("blas", &[])),
            ("libs/lapack/KnapSaC.toml", &toml("lapack", &[])),
            ("libs/other/KnapSaC.toml", &toml("blas", &[])),
        ],
    );
    setup.dir.tag(&numerics, "blas-v1.0.0", false);
    numerics
}

#[test]
fn a_dir_changed_to_another_package_of_the_repository_does_not_fit() {
    let setup = Setup::new();
    let numerics = numerics(&setup);
    let project = [requires("blas", &numerics, "1")];
    let first = setup.lock(&project, false).unwrap();
    assert_eq!(repository(&first, "blas").dir.as_str(), "libs/blas");
    setup.messages();

    setup.edit_lock("dir = \"libs/blas\"", "dir = \"libs/lapack\"");
    let reason = format!(
        "KnapSaC.lock has blas in libs/lapack, but {} at blas-v1.0.0 ({}) has it in libs/blas",
        numerics.display(),
        &repository(&first, "blas").commit.as_str()[..8]
    );
    assert_locked_does_not_fit(setup.lock(&project, true), &reason);
    assert_eq!(setup.lock(&project, false).unwrap(), first);
    assert_eq!(LockFile::read(&setup.lock_path()).unwrap(), Some(first));
    assert_eq!(setup.messages(), "");
}

#[test]
fn a_dir_that_the_root_does_not_list_does_not_fit() {
    let setup = Setup::new();
    let numerics = numerics(&setup);
    let project = [requires("blas", &numerics, "1")];
    let first = setup.lock(&project, false).unwrap();

    // `libs/other` holds a `KnapSaC.toml` of `blas` too, but the root does
    // not list it.
    setup.edit_lock("dir = \"libs/blas\"", "dir = \"libs/other\"");
    let reason = format!(
        "KnapSaC.lock has blas in libs/other, but {} at blas-v1.0.0 ({}) has it in libs/blas",
        numerics.display(),
        &repository(&first, "blas").commit.as_str()[..8]
    );
    assert_locked_does_not_fit(setup.lock(&project, true), &reason);
    assert_eq!(setup.lock(&project, false).unwrap(), first);
    assert_eq!(LockFile::read(&setup.lock_path()).unwrap(), Some(first));
}

#[test]
fn a_dependencies_list_changed_by_hand_does_not_fit() {
    let setup = Setup::new();
    let (blas, fft) = (remote(&setup.dir, "blas"), remote(&setup.dir, "fft"));
    release(&setup.dir, &blas, "blas", "1.0.0", &[]);
    release(
        &setup.dir,
        &fft,
        "fft",
        "1.0.0",
        &[requires("blas", &blas, "1")],
    );
    let project = [requires("fft", &fft, "1")];
    let first = setup.lock(&project, false).unwrap();
    assert_eq!(
        first.packages[&name("fft")].dependencies,
        [name("blas")].into()
    );

    let text = setup.lock_text();
    let fft_entry = text.find("name = \"fft\"").unwrap();
    let edited = text[..fft_entry].to_string()
        + &text[fft_entry..].replacen("dependencies = [\"blas\"]", "dependencies = []", 1);
    std::fs::write(setup.lock_path(), edited).unwrap();
    assert_locked_does_not_fit(
        setup.lock(&project, true),
        "the dependencies of fft 1.0.0 in KnapSaC.lock are not those that its KnapSaC.toml declares",
    );
    assert_eq!(setup.lock(&project, false).unwrap(), first);
    assert_eq!(LockFile::read(&setup.lock_path()).unwrap(), Some(first));
}

#[test]
fn checking_with_every_locked_version_in_the_cache_does_not_contact_the_remote() {
    let setup = Setup::new();
    let (blas, fft) = (remote(&setup.dir, "blas"), remote(&setup.dir, "fft"));
    release(&setup.dir, &blas, "blas", "1.0.0", &[]);
    release(
        &setup.dir,
        &fft,
        "fft",
        "1.0.0",
        &[requires("blas", &blas, "1")],
    );
    let utils = setup.dir.dir("utils");
    std::fs::write(
        utils.join("KnapSaC.toml"),
        toml("utils", &[requires("fft", &fft, "1")]),
    )
    .unwrap();
    let project = [
        requires("fft", &fft, "1"),
        "utils = { relative-path = \"../utils\" }".to_string(),
    ];
    let first = setup.lock(&project, false).unwrap();
    setup.messages();

    // Without the remotes, contacting them would fail.
    std::fs::rename(&blas, setup.dir.path().join("blas-gone")).unwrap();
    std::fs::rename(&fft, setup.dir.path().join("fft-gone")).unwrap();
    assert_eq!(setup.lock(&project, false).unwrap(), first);
    assert_eq!(setup.lock(&project, true).unwrap(), first);
    assert_eq!(setup.messages(), "");
}
