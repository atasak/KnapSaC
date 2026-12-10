use std::cell::Cell;
use std::path::{Path, PathBuf};

use crate::cache::Cache;
use crate::cache::CacheError;
use crate::file_access::git::git_command;
use crate::git::{Git, run_git};
use crate::index::{Location, PackageIndex};
use crate::manifest::configuration::{Configuration, Package};
use crate::manifest::identifiers::PackageName;
use crate::manifest::lock_file::{LockFile, PackageKind, Reference, Repository, Source};
use crate::output::{Output, Verbosity};
use crate::project::ProjectLock;
use crate::resolution::ResolutionError;
use crate::resolution::locking::{lock_versions, update_versions};
use crate::testing::{FakeDownload, OutputBuffer, TestDir};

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
        let project = self.project(dependencies);
        let project_lock = ProjectLock::take(&self.project_dir(), &self.output).unwrap();
        let git = Git::new(&self.output);
        let cache = Cache::open(&self.dir.path().join("cache"), &self.output).unwrap();
        lock_versions(
            &project_lock,
            &project,
            locked,
            &git,
            &cache,
            &self.index(),
            &self.output,
        )
    }

    /// Writes the project `matrix` with `dependencies`, and runs
    /// `knapsac update` with `names`.
    fn update(&self, dependencies: &[String], names: &[&str]) -> Result<LockFile, ResolutionError> {
        let project = self.project(dependencies);
        let names: Vec<PackageName> = names.iter().map(|n| name(n)).collect();
        let project_lock = ProjectLock::take(&self.project_dir(), &self.output).unwrap();
        let git = Git::new(&self.output);
        let cache = Cache::open(&self.dir.path().join("cache"), &self.output).unwrap();
        update_versions(
            &project_lock,
            &project,
            &names,
            false,
            &git,
            &cache,
            &self.index(),
            &self.output,
        )
    }

    /// The package index of one command, in the file `index.toml` of the
    /// test directory, which a test writes if it needs it.
    fn index(&self) -> PackageIndex {
        PackageIndex::new(
            Ok(Location::File(self.dir.join("index.toml"))),
            Box::new(FakeDownload::default()),
        )
    }

    /// Writes the `KnapSaC.toml` of the project `matrix` with
    /// `dependencies`, and returns its `[package]`.
    fn project(&self, dependencies: &[String]) -> Package {
        let file = self.project_dir().join("KnapSaC.toml");
        let text = toml("matrix", dependencies);
        std::fs::write(&file, &text).unwrap();
        Configuration::parse(&text, &file).unwrap().package.unwrap()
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
            "Run `knapsac build` without --locked, and commit the changed KnapSaC.lock."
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

/// Removes the tag `tag` from the bare repository `remote`.
fn remove_tag(remote: &Path, tag: &str) {
    run_git(
        git_command()
            .arg("--git-dir")
            .arg(remote)
            .args(["tag", "--delete", tag]),
    )
    .unwrap();
}

/// The first 8 characters of the locked commit of `name`.
fn short_commit(lock: &LockFile, package: &str) -> String {
    repository(lock, package).commit.as_str()[..8].to_string()
}

#[test]
fn a_moved_tag_is_noticed_when_choosing_again_and_accepted_only_by_updating_its_package() {
    let setup = Setup::new();
    let (blas, fft, window) = (
        remote(&setup.dir, "blas"),
        remote(&setup.dir, "fft"),
        remote(&setup.dir, "window"),
    );
    release(&setup.dir, &blas, "blas", "1.0.0", &[]);
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    release(&setup.dir, &window, "window", "1.0.0", &[]);
    let two = [requires("blas", &blas, "1"), requires("fft", &fft, "1")];
    let first = setup.lock(&two, false).unwrap();
    let text = setup.lock_text();
    setup.messages();

    // The tag moves to a new commit with the same files.
    setup
        .dir
        .new_commit(&fft, &[("KnapSaC.toml", &toml("fft", &[]))]);
    remove_tag(&fft, "v1.0.0");
    setup.dir.tag(&fft, "v1.0.0", false);

    // While the lock file fits, the locked commit is used.
    assert_eq!(setup.lock(&two, false).unwrap(), first);

    let three = [
        requires("blas", &blas, "1"),
        requires("fft", &fft, "1"),
        requires("window", &window, "1"),
    ];
    let moved = |result: Result<LockFile, ResolutionError>| {
        let error = result.unwrap_err();
        let ResolutionError::Cache(CacheError::MovedTag { expected, found }) = &error else {
            panic!("not a moved tag: {error:?}");
        };
        assert_eq!(expected.commit, repository(&first, "fft").commit);
        assert_eq!(
            error.to_string(),
            format!(
                "the tag `v1.0.0` of {} points to {found} instead of {}; `knapsac update fft` accepts the new commit",
                fft.display(),
                expected.commit
            )
        );
    };
    moved(setup.lock(&three, false));
    moved(setup.update(&three, &["blas"]));
    assert_eq!(setup.lock_text(), text);
    setup.messages();

    let lock = setup.update(&three, &["fft"]).unwrap();
    assert_ne!(
        repository(&lock, "fft").commit,
        repository(&first, "fft").commit
    );
    assert_eq!(locked_version(&lock, "fft"), "1.0.0");
    assert_eq!(
        setup.messages(),
        format!(
            "Updating fft v1.0.0 {} -> {}\nAdding window v1.0.0\n",
            short_commit(&first, "fft"),
            short_commit(&lock, "fft")
        )
    );
    assert_eq!(LockFile::read(&setup.lock_path()).unwrap(), Some(lock));
}

#[test]
fn a_gone_locked_tag_is_noticed_when_choosing_again_also_with_its_commit_in_the_cache() {
    let setup = Setup::new();
    let (blas, fft) = (remote(&setup.dir, "blas"), remote(&setup.dir, "fft"));
    release(&setup.dir, &blas, "blas", "1.0.0", &[]);
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    release(&setup.dir, &fft, "fft", "1.1.0", &[]);
    let one = [requires("fft", &fft, "=1.0.0")];
    let first = setup.lock(&one, false).unwrap();
    setup.messages();
    remove_tag(&fft, "v1.0.0");

    // The manifest entry of the locked commit is in the cache, so a lock
    // file that fits notices nothing.
    assert_eq!(setup.lock(&one, false).unwrap(), first);

    let two = [requires("blas", &blas, "1"), requires("fft", &fft, "1")];
    let error = setup.lock(&two, false).unwrap_err();
    assert!(
        matches!(error, ResolutionError::Cache(CacheError::MissingTag { .. })),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        format!(
            "the tag `v1.0.0` of {}, at {}, no longer exists; `knapsac update fft` chooses another version",
            fft.display(),
            repository(&first, "fft").commit
        )
    );
    assert_eq!(LockFile::read(&setup.lock_path()).unwrap(), Some(first));
    setup.messages();

    let lock = setup.update(&two, &[]).unwrap();
    assert_eq!(locked_version(&lock, "fft"), "1.1.0");
    assert_eq!(
        setup.messages(),
        "Adding blas v1.0.0\nUpdating fft v1.0.0 -> v1.1.0\n"
    );
}

#[test]
fn update_with_names_keeps_every_other_locked_version() {
    let setup = Setup::new();
    let (blas, fft) = (remote(&setup.dir, "blas"), remote(&setup.dir, "fft"));
    release(&setup.dir, &blas, "blas", "1.0.0", &[]);
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    let project = [requires("blas", &blas, "1"), requires("fft", &fft, "1")];
    setup.update(&project, &[]).unwrap();
    assert_eq!(setup.messages(), "Adding blas v1.0.0\nAdding fft v1.0.0\n");
    release(&setup.dir, &blas, "blas", "1.1.0", &[]);
    release(&setup.dir, &fft, "fft", "1.1.0", &[]);

    let lock = setup.update(&project, &["fft"]).unwrap();
    assert_eq!(locked_version(&lock, "blas"), "1.0.0");
    assert_eq!(locked_version(&lock, "fft"), "1.1.0");
    assert_eq!(setup.messages(), "Updating fft v1.0.0 -> v1.1.0\n");

    let lock = setup.update(&project, &[]).unwrap();
    assert_eq!(locked_version(&lock, "blas"), "1.1.0");
    assert_eq!(setup.messages(), "Updating blas v1.0.0 -> v1.1.0\n");
    assert_eq!(LockFile::read(&setup.lock_path()).unwrap(), Some(lock));
}

#[test]
fn update_with_names_gives_the_conflict_with_the_command_that_changes_the_locked_packages() {
    let setup = Setup::new();
    let (blas, fft) = (remote(&setup.dir, "blas"), remote(&setup.dir, "fft"));
    release(&setup.dir, &fft, "fft", "0.3.0", &[]);
    release(&setup.dir, &fft, "fft", "0.4.0", &[]);
    release(
        &setup.dir,
        &blas,
        "blas",
        "1.4.0",
        &[requires("fft", &fft, "^0.3")],
    );
    release(
        &setup.dir,
        &blas,
        "blas",
        "1.5.0",
        &[requires("fft", &fft, "^0.4")],
    );
    let before = [requires("blas", &blas, "1"), requires("fft", &fft, "0.4")];
    setup.update(&before, &[]).unwrap();
    let text = setup.lock_text();

    let after = [requires("blas", &blas, "1"), requires("fft", &fft, "0.3")];
    let error = setup.update(&after, &["fft"]).unwrap_err();
    assert!(
        matches!(error, ResolutionError::Conflict { .. }),
        "{error:?}"
    );
    assert_eq!(error.to_string(), "no version of fft fits all requirements");
    assert_eq!(
        error.details(),
        [
            "matrix depends on fft ^0.3",
            "blas 1.5.0 depends on fft ^0.4",
            "So matrix cannot use blas 1.5.0 together with fft ^0.3.",
            "To change these too, run `knapsac update blas fft`.",
        ]
    );
    assert_eq!(setup.lock_text(), text);
    setup.messages();

    let lock = setup.update(&after, &["blas", "fft"]).unwrap();
    assert_eq!(locked_version(&lock, "blas"), "1.4.0");
    assert_eq!(locked_version(&lock, "fft"), "0.3.0");
    assert_eq!(
        setup.messages(),
        "Updating blas v1.5.0 -> v1.4.0\nUpdating fft v0.4.0 -> v0.3.0\n"
    );
}

#[test]
fn update_with_names_reports_the_requirement_that_excludes_a_kept_version() {
    let setup = Setup::new();
    let (blas, fft) = (remote(&setup.dir, "blas"), remote(&setup.dir, "fft"));
    release(&setup.dir, &blas, "blas", "1.0.0", &[]);
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    release(&setup.dir, &fft, "fft", "2.0.0", &[]);
    let before = [requires("blas", &blas, "1"), requires("fft", &fft, "1")];
    setup.update(&before, &[]).unwrap();
    let text = setup.lock_text();
    setup.messages();

    let after = [requires("blas", &blas, "1"), requires("fft", &fft, "^2")];
    let error = setup.update(&after, &["blas"]).unwrap_err();
    assert!(
        matches!(error, ResolutionError::Conflict { .. }),
        "{error:?}"
    );
    assert_eq!(error.to_string(), "no version of fft fits all requirements");
    assert_eq!(
        error.details(),
        [
            "matrix depends on fft ^2",
            "So matrix cannot use fft ^2.",
            "To change these too, run `knapsac update blas fft`.",
        ]
    );
    assert_eq!(setup.lock_text(), text);
}

#[test]
fn update_of_a_name_that_is_not_in_the_build_is_an_error() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    let project = [requires("fft", &fft, "1")];
    let check = |result: Result<LockFile, ResolutionError>| {
        let error = result.unwrap_err();
        assert!(
            matches!(error, ResolutionError::NotInBuild { .. }),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            "fftw is not a package in the build of matrix"
        );
    };
    // Without a lock file, in the result.
    check(setup.update(&project, &["fftw"]));
    assert!(!setup.lock_path().exists());
    // With one, in the lock file.
    setup.update(&project, &[]).unwrap();
    let text = setup.lock_text();
    check(setup.update(&project, &["fft", "fftw"]));
    assert_eq!(setup.lock_text(), text);
}

#[test]
fn update_of_the_project_or_a_path_dependency_changes_nothing() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    let utils = setup.dir.dir("utils");
    std::fs::write(utils.join("KnapSaC.toml"), toml("utils", &[])).unwrap();
    let project = [
        requires("fft", &fft, "1"),
        "utils = { relative-path = \"../utils\" }".to_string(),
    ];
    let first = setup.update(&project, &[]).unwrap();
    let text = setup.lock_text();
    setup.messages();
    release(&setup.dir, &fft, "fft", "1.1.0", &[]);

    assert_eq!(setup.update(&project, &["matrix", "utils"]).unwrap(), first);
    assert_eq!(setup.lock_text(), text);
    assert_eq!(setup.messages(), "");
}

#[test]
fn a_branch_only_moves_with_update() {
    let setup = Setup::new();
    let (blas, plot) = (remote(&setup.dir, "blas"), remote(&setup.dir, "plot"));
    release(&setup.dir, &blas, "blas", "1.0.0", &[]);
    setup
        .dir
        .new_commit(&plot, &[("KnapSaC.toml", &toml("plot", &[]))]);
    let branch = format!(
        "plot = {{ git = \"{}\", branch = \"main\" }}",
        plot.display()
    );
    let first = setup.lock(std::slice::from_ref(&branch), false).unwrap();
    setup.messages();
    setup
        .dir
        .new_commit(&plot, &[("KnapSaC.toml", &toml("plot", &[]))]);

    // Choosing again keeps the locked commit of the branch.
    let project = [branch.clone(), requires("blas", &blas, "1")];
    let lock = setup.lock(&project, false).unwrap();
    assert_eq!(repository(&lock, "plot"), repository(&first, "plot"));
    assert_eq!(setup.messages(), "Adding blas v1.0.0\n");
    assert_eq!(setup.update(&project, &["blas"]).unwrap(), lock);

    let lock = setup.update(&project, &["plot"]).unwrap();
    assert_ne!(
        repository(&lock, "plot").commit,
        repository(&first, "plot").commit
    );
    assert_eq!(
        setup.messages(),
        format!(
            "Updating plot main {} -> {}\n",
            short_commit(&first, "plot"),
            short_commit(&lock, "plot")
        )
    );
}

#[test]
fn unchecked_requirements_are_warned_about_also_when_the_lock_file_fits() {
    let setup = Setup::new();
    let solvers = remote(&setup.dir, "solvers");
    let fft = setup.dir.dir("fft");
    std::fs::write(fft.join("KnapSaC.toml"), toml("fft", &[])).unwrap();
    let deps = [
        requires("fft", &setup.dir.join("fft-remote"), "0.3"),
        requires("matrix", &setup.dir.join("matrix-remote"), "2.0"),
    ];
    release(&setup.dir, &solvers, "solvers", "1.0.0", &deps);
    let project = [
        "fft = { relative-path = \"../fft\" }".to_string(),
        requires("solvers", &solvers, "1"),
    ];
    let warnings = "warning: solvers 1.0.0 requires fft ^0.3, which is not checked: matrix uses fft from ../fft\n\
                    warning: solvers 1.0.0 requires matrix ^2.0, which is not checked: matrix is the project\n";
    let first = setup.lock(&project, false).unwrap();
    assert_eq!(
        setup.messages(),
        format!("{warnings}Adding solvers v1.0.0\n")
    );
    let text = setup.lock_text();

    assert_eq!(setup.lock(&project, false).unwrap(), first);
    assert_eq!(setup.messages(), warnings);
    assert_eq!(setup.lock(&project, true).unwrap(), first);
    assert_eq!(setup.messages(), warnings);
    assert_eq!(setup.lock_text(), text);
}

#[test]
fn another_tag_on_the_same_commit_is_printed_with_both_tags() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    let project = [requires("fft", &fft, "1")];
    let first = setup.lock(&project, false).unwrap();
    setup.messages();
    setup.dir.tag(&fft, "fft-v1.0.0", false);

    // The locked tag still fits; only updating chooses the other tag.
    assert_eq!(setup.lock(&project, false).unwrap(), first);
    assert_eq!(setup.messages(), "");
    let lock = setup.update(&project, &[]).unwrap();
    assert_eq!(
        repository(&lock, "fft").commit,
        repository(&first, "fft").commit
    );
    assert_eq!(
        setup.messages(),
        "Updating fft v1.0.0 (tag v1.0.0 -> fft-v1.0.0)\n"
    );
}

/// Writes the package index `index.toml`, or replaces it, with the package
/// `name` in the repository `remote`.
fn write_index(setup: &Setup, name: &str, remote: &Path) {
    std::fs::write(
        setup.dir.join("index.toml"),
        format!(
            "version = 1\n\n[packages]\n{name} = {{ git = \"{}\" }}\n",
            remote.display()
        ),
    )
    .unwrap();
}

/// Makes the source entry of the locked version of `package` in the cache.
fn download(setup: &Setup, lock: &LockFile, package: &str) {
    let repository = repository(lock, package);
    let Reference::Version { tag, .. } = &repository.reference else {
        panic!("{package} has no version");
    };
    let git = Git::new(&setup.output);
    let cache = Cache::open(&setup.dir.path().join("cache"), &setup.output).unwrap();
    cache
        .download_tag(
            &git,
            &repository.git,
            tag,
            &repository.commit,
            &name(package),
            &setup.output,
        )
        .unwrap();
}

/// A copy of the bare repository `remote` at `to`, as when a repository
/// moves.
fn copy_remote(setup: &Setup, remote: &Path, to: &str) -> PathBuf {
    let copy = setup.dir.path().join(to);
    run_git(
        git_command()
            .arg("clone")
            .arg("--bare")
            .arg(remote)
            .arg(&copy),
    )
    .unwrap();
    run_git(git_command().arg("--git-dir").arg(&copy).args([
        "config",
        "uploadpack.allowFilter",
        "true",
    ]))
    .unwrap();
    copy
}

#[test]
fn a_build_with_every_version_in_the_cache_does_not_read_the_index() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    write_index(&setup, "fft", &fft);
    let project = ["fft = \"1\"".to_string()];
    let first = setup.lock(&project, false).unwrap();
    assert_eq!(repository(&first, "fft").source, Source::Index);
    download(&setup, &first, "fft");
    setup.messages();

    // Reading the index would now fail.
    std::fs::remove_file(setup.dir.join("index.toml")).unwrap();
    assert_eq!(setup.lock(&project, false).unwrap(), first);
    assert_eq!(setup.lock(&project, true).unwrap(), first);
    assert_eq!(setup.messages(), "");
}

#[test]
fn a_new_url_in_the_index_is_written_to_the_lock_file_when_the_locked_tag_fits() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    write_index(&setup, "fft", &fft);
    let project = ["fft = \"1\"".to_string()];
    let first = setup.lock(&project, false).unwrap();
    let text = setup.lock_text();
    setup.messages();

    // The repository moves, and gets a new version.
    let moved = copy_remote(&setup, &fft, "moved-fft");
    release(&setup.dir, &moved, "fft", "1.1.0", &[]);
    write_index(&setup, "fft", &moved);

    // `--locked` does not allow writing the new URL.
    let error = setup.lock(&project, true).unwrap_err();
    assert!(
        matches!(error, ResolutionError::NewUrlLocked { .. }),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "the index gives a new URL for fft, and --locked does not allow writing it"
    );
    assert_eq!(
        error.details(),
        [
            format!("KnapSaC.lock:  {}", fft.display()),
            format!("the index:     {}", moved.display()),
            "Run `knapsac update fft` to use the new URL.".to_string(),
        ]
    );
    assert_eq!(setup.lock_text(), text);

    // Without it, the locked version is kept at the new URL.
    let lock = setup.lock(&project, false).unwrap();
    let locked = repository(&lock, "fft");
    assert_eq!(locked.git.as_str(), moved.to_str().unwrap());
    assert_eq!(locked.source, Source::Index);
    assert_eq!(locked.commit, repository(&first, "fft").commit);
    assert_eq!(locked_version(&lock, "fft"), "1.0.0");
    assert_eq!(
        setup.messages(),
        format!("Moving fft {} -> {}\n", fft.display(), moved.display())
    );
    assert_eq!(LockFile::read(&setup.lock_path()).unwrap(), Some(lock));
}

#[test]
fn another_spelling_of_the_locked_url_in_the_index_is_not_a_move() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft.git");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    write_index(&setup, "fft", &fft);
    let project = ["fft = \"1\"".to_string()];
    let first = setup.lock(&project, false).unwrap();
    let text = setup.lock_text();
    setup.messages();

    // The index now gives the URL without `.git`.
    let spelled = fft.with_extension("");
    write_index(&setup, "fft", &spelled);

    // `--locked` keeps the lock file's spelling, without an error.
    assert_eq!(setup.lock(&project, true).unwrap(), first);
    assert_eq!(setup.lock_text(), text);

    // Without it, the index's spelling is written, without `Moving`.
    let lock = setup.lock(&project, false).unwrap();
    let locked = repository(&lock, "fft");
    assert_eq!(locked.git.as_str(), spelled.to_str().unwrap());
    assert_eq!(locked.commit, repository(&first, "fft").commit);
    assert_eq!(setup.messages(), "");
    assert_eq!(LockFile::read(&setup.lock_path()).unwrap(), Some(lock));
    assert_eq!(
        setup.lock_text(),
        text.replace(fft.to_str().unwrap(), spelled.to_str().unwrap())
    );

    // Choosing again prints no change for the other spelling either.
    write_index(&setup, "fft", &fft);
    let lock = setup.update(&project, &[]).unwrap();
    assert_eq!(repository(&lock, "fft").git.as_str(), fft.to_str().unwrap());
    assert_eq!(setup.messages(), "");
    assert_eq!(setup.lock_text(), text);
}

#[test]
fn update_with_the_name_writes_the_new_url_of_the_index() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    write_index(&setup, "fft", &fft);
    let project = ["fft = \"1\"".to_string()];
    let first = setup.lock(&project, false).unwrap();
    setup.messages();
    let moved = copy_remote(&setup, &fft, "moved-fft");
    write_index(&setup, "fft", &moved);
    let error = setup.lock(&project, true).unwrap_err();
    assert!(
        error
            .details()
            .contains(&"Run `knapsac update fft` to use the new URL."),
        "{error:?}"
    );

    let lock = setup.update(&project, &["fft"]).unwrap();
    assert_eq!(
        repository(&lock, "fft").git.as_str(),
        moved.to_str().unwrap()
    );
    assert_eq!(
        repository(&lock, "fft").commit,
        repository(&first, "fft").commit
    );
    assert_eq!(
        setup.messages(),
        format!("Moving fft {} -> {}\n", fft.display(), moved.display())
    );
    assert_eq!(setup.lock(&project, true).unwrap(), lock);
}

#[test]
fn a_new_url_in_the_index_whose_locked_tag_moved_is_the_error_of_a_moved_tag() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    write_index(&setup, "fft", &fft);
    let project = ["fft = \"1\"".to_string()];
    let first = setup.lock(&project, false).unwrap();
    let text = setup.lock_text();

    // At the new URL, the tag points to another commit.
    let moved = copy_remote(&setup, &fft, "moved-fft");
    setup
        .dir
        .new_commit(&moved, &[("KnapSaC.toml", &toml("fft", &[]))]);
    remove_tag(&moved, "v1.0.0");
    setup.dir.tag(&moved, "v1.0.0", false);
    write_index(&setup, "fft", &moved);

    let error = setup.lock(&project, false).unwrap_err();
    let ResolutionError::Cache(CacheError::MovedTag { expected, found }) = &error else {
        panic!("not a moved tag: {error:?}");
    };
    assert_eq!(expected.commit, repository(&first, "fft").commit);
    assert_eq!(
        error.to_string(),
        format!(
            "the tag `v1.0.0` of {} points to {found} instead of {}; `knapsac update fft` accepts the new commit",
            moved.display(),
            expected.commit
        )
    );
    assert_eq!(setup.lock_text(), text);
}

#[test]
fn a_locked_package_that_the_index_no_longer_lists_is_an_error_when_the_index_is_read() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    write_index(&setup, "fft", &fft);
    let project = ["fft = \"1\"".to_string()];
    setup.lock(&project, false).unwrap();
    std::fs::write(setup.dir.join("index.toml"), "version = 1\n\n[packages]\n").unwrap();
    let error = setup.lock(&project, false).unwrap_err();
    assert!(
        matches!(error, ResolutionError::NotInIndex { .. }),
        "{error:?}"
    );
}

#[test]
fn a_package_no_longer_declared_from_the_index_does_not_fit() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    write_index(&setup, "fft", &fft);
    let first = setup.lock(&["fft = \"1\"".to_string()], false).unwrap();
    let project = [requires("fft", &fft, "1")];
    assert_locked_does_not_fit(
        setup.lock(&project, true),
        "fft 1.0.0 is from the index in KnapSaC.lock, but no package declares it from the index",
    );
    let lock = setup.lock(&project, false).unwrap();
    assert_eq!(repository(&lock, "fft").source, Source::Git);
    assert_eq!(
        repository(&lock, "fft").commit,
        repository(&first, "fft").commit
    );
}
