use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use proptest::prelude::*;
use semver::{Version, VersionReq};

use crate::cache::package::GitPackage;
use crate::cache::{Cache, CacheError, Revision, Unversioned};
use crate::file_access::FileAccessError;
use crate::file_access::git::git_command;
use crate::git::{Git, run_git};
use crate::index::{Index, IndexError, Location, PackageIndex};
use crate::manifest::configuration::{Configuration, PackagePath};
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::{Commit, PackageName, RefName};
use crate::manifest::lock_file::{LockFile, PackageKind, Reference, Repository, Source};
use crate::output::{Output, Verbosity};
use crate::resolution::ResolutionError;
use crate::resolution::choice::{Keep, Repositories, choose_versions, choose_with};
use crate::testing::{FakeDownload, OutputBuffer, TestDir, no_output};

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

/// A dependency on `name` from the repository `remote`, with `more`, such
/// as `version = "1"`.
fn git(name: &str, remote: &Path, more: &str) -> String {
    format!("{name} = {{ git = \"{}\", {more} }}", remote.display())
}

/// A dependency on `name` from `remote` with the requirement `requirement`.
fn requires(name: &str, remote: &Path, requirement: &str) -> String {
    git(name, remote, &format!("version = \"{requirement}\""))
}

/// Creates a bare remote that allows fetches with a filter, with one empty
/// commit.
fn remote(dir: &TestDir, name: &str) -> PathBuf {
    let remote = dir.bare_remote(name, &[]);
    git_config(&remote, &["config", "uploadpack.allowFilter", "true"]);
    remote
}

/// Runs `git` with `args` in the bare repository `remote`.
fn git_config(remote: &Path, args: &[&str]) {
    run_git(git_command().arg("--git-dir").arg(remote).args(args)).unwrap();
}

/// Commits the `KnapSaC.toml` of `name` with `dependencies` on top of
/// `remote`, and tags it `v<version>`.
fn release(dir: &TestDir, remote: &Path, name: &str, version: &str, dependencies: &[String]) {
    dir.new_commit(remote, &[("KnapSaC.toml", &toml(name, dependencies))]);
    dir.tag(remote, &format!("v{version}"), false);
}

/// What a test needs: the test directory, the output, whose messages are
/// kept, and the package index, in the file `index.toml` of the test
/// directory, which a test writes if it needs it.
struct Setup {
    dir: TestDir,
    buffer: OutputBuffer,
    output: Output,
    index: PackageIndex,
}

impl Setup {
    fn new() -> Self {
        let buffer = OutputBuffer::default();
        let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
        let dir = TestDir::new();
        let index = PackageIndex::new(
            Ok(Location::File(dir.join("index.toml"))),
            Box::new(FakeDownload::default()),
        );
        Setup {
            dir,
            buffer,
            output,
            index,
        }
    }

    /// Writes the project `matrix` with `dependencies` in the directory
    /// `matrix`, and chooses its versions with `locked`.
    fn choose(
        &self,
        dependencies: &[String],
        locked: Option<&LockFile>,
    ) -> Result<LockFile, ResolutionError> {
        let project_dir = self.dir.path().join("matrix");
        if !project_dir.exists() {
            self.dir.dir("matrix");
        }
        let file = project_dir.join("KnapSaC.toml");
        let project = Configuration::parse(&toml("matrix", dependencies), &file)
            .unwrap()
            .package
            .unwrap();
        let git = Git::new(&self.output);
        let cache = Cache::open(&self.dir.path().join("cache"), &self.output).unwrap();
        let keep = locked.map_or(Keep::Nothing, Keep::Fitting);
        choose_versions(
            &project_dir,
            &project,
            keep,
            &git,
            &cache,
            &self.index,
            &self.output,
        )
    }

    /// Writes the package `name` with `dependencies` in the directory
    /// `name`, for a path dependency.
    fn path_package(&self, name: &str, dependencies: &[String]) {
        let dir = self.dir.dir(name);
        std::fs::write(dir.join("KnapSaC.toml"), toml(name, dependencies)).unwrap();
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

/// The names that `package` depends on in `lock`.
fn dependencies(lock: &LockFile, package: &str) -> Vec<String> {
    lock.packages[&name(package)]
        .dependencies
        .iter()
        .map(PackageName::to_string)
        .collect()
}

/// The commit of `HEAD` of the bare repository `remote`.
fn head(remote: &Path) -> Commit {
    let out = run_git(
        git_command()
            .arg("--git-dir")
            .arg(remote)
            .args(["rev-parse", "HEAD"]),
    )
    .unwrap();
    Commit::new(out.trim()).unwrap()
}

#[test]
fn the_highest_fitting_version_is_chosen_and_locked() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    for v in ["0.9.0", "1.0.0", "1.1.0", "2.0.0"] {
        release(&setup.dir, &fft, "fft", v, &[]);
    }
    let lock = setup.choose(&[requires("fft", &fft, "1")], None).unwrap();
    assert_eq!(locked_version(&lock, "fft"), "1.1.0");
    let fft_entry = repository(&lock, "fft");
    assert_eq!(fft_entry.dir.as_str(), ".");
    assert_eq!(fft_entry.commit, {
        let tags = Git::new(&no_output())
            .list_tags(&GitUrl::new(fft.to_str().unwrap()).unwrap())
            .unwrap();
        tags.into_iter()
            .find(|tag| tag.name.as_str() == "v1.1.0")
            .unwrap()
            .commit
    });
    match &fft_entry.reference {
        Reference::Version { tag, .. } => assert_eq!(tag.as_str(), "v1.1.0"),
        other => panic!("not a version: {other:?}"),
    }
    assert_eq!(lock.packages[&name("matrix")].kind, PackageKind::Project);
    assert_eq!(dependencies(&lock, "matrix"), ["fft"]);
    assert_eq!(dependencies(&lock, "fft"), Vec::<String>::new());
    assert_eq!(setup.buffer.text(), "");
}

#[test]
fn a_choice_that_needs_backtracking() {
    let setup = Setup::new();
    let (blas, fft) = (remote(&setup.dir, "blas"), remote(&setup.dir, "fft"));
    release(&setup.dir, &fft, "fft", "0.3.0", &[]);
    release(&setup.dir, &fft, "fft", "0.4.0", &[]);
    release(
        &setup.dir,
        &blas,
        "blas",
        "1.2.0",
        &[requires("fft", &fft, "0.3")],
    );
    release(
        &setup.dir,
        &blas,
        "blas",
        "1.3.0",
        &[requires("fft", &fft, "0.4")],
    );
    let project = [requires("blas", &blas, "1.2"), requires("fft", &fft, "0.3")];
    let lock = setup.choose(&project, None).unwrap();
    assert_eq!(locked_version(&lock, "blas"), "1.2.0");
    assert_eq!(locked_version(&lock, "fft"), "0.3.0");
    assert_eq!(dependencies(&lock, "blas"), ["fft"]);
}

/// Commits a `README` without a `KnapSaC.toml` on top of `remote`, and tags
/// it `v<version>`, a version that is skipped.
fn release_without_package(dir: &TestDir, remote: &Path, version: &str) {
    dir.new_commit(remote, &[("README", "no package\n")]);
    dir.tag(remote, &format!("v{version}"), false);
}

/// The warning for a version of `remote` without a `KnapSaC.toml`.
fn no_toml_warning(remote: &Path, version: &str) -> String {
    format!(
        "warning: skipping v{version} of {}: the root has no KnapSaC.toml\n",
        remote.display()
    )
}

#[test]
fn no_version_fits_gives_the_report_of_the_design() {
    let setup = Setup::new();
    let (blas, fft) = (remote(&setup.dir, "blas"), remote(&setup.dir, "fft"));
    release(&setup.dir, &fft, "fft", "0.3.0", &[]);
    release(&setup.dir, &fft, "fft", "0.4.0", &[]);
    for v in ["1.2.0", "1.3.0", "1.4.1"] {
        release(
            &setup.dir,
            &blas,
            "blas",
            v,
            &[requires("fft", &fft, "0.4")],
        );
    }
    // A skipped version is left out of the printed range.
    release_without_package(&setup.dir, &blas, "1.5.0");
    let project = [requires("blas", &blas, "1.2"), requires("fft", &fft, "0.3")];
    let error = setup.choose(&project, None).unwrap_err();
    let ResolutionError::Conflict { name: found, .. } = &error else {
        panic!("not a conflict: {error:?}");
    };
    assert_eq!(found, &name("fft"));
    assert_eq!(error.to_string(), "no version of fft fits all requirements");
    assert_eq!(
        error.details(),
        [
            "matrix depends on fft ^0.3",
            "matrix depends on blas ^1.2",
            "blas 1.2.0 to 1.4.1 depend on fft ^0.4",
            "So matrix cannot use blas ^1.2 together with fft ^0.3.",
        ]
    );
    assert_eq!(setup.buffer.text(), no_toml_warning(&blas, "1.5.0"));
}

#[test]
fn a_conflict_below_the_project_names_the_package_of_the_conflict() {
    let setup = Setup::new();
    let (a, b, x) = (
        remote(&setup.dir, "a"),
        remote(&setup.dir, "b"),
        remote(&setup.dir, "x"),
    );
    release(&setup.dir, &x, "x", "1.0.0", &[]);
    release(&setup.dir, &x, "x", "2.0.0", &[]);
    release(&setup.dir, &a, "a", "1.0.0", &[requires("x", &x, "1")]);
    release(&setup.dir, &b, "b", "1.0.0", &[requires("x", &x, "2")]);
    let project = [requires("a", &a, "1"), requires("b", &b, "1")];
    let error = setup.choose(&project, None).unwrap_err();
    assert_eq!(error.to_string(), "no version of x fits all requirements");
    assert_eq!(
        error.details(),
        [
            "matrix depends on a ^1",
            "matrix depends on b ^1",
            "a 1.0.0 depends on x ^1",
            "b 1.0.0 depends on x ^2",
            "So matrix cannot use a ^1 together with b ^1.",
        ]
    );
}

#[test]
fn no_known_version_fits_gives_the_versions_that_exist() {
    let setup = Setup::new();
    let (solvers, fft) = (remote(&setup.dir, "solvers"), remote(&setup.dir, "fft"));
    for v in ["0.1.0", "0.2.0", "0.3.4"] {
        release(&setup.dir, &fft, "fft", v, &[]);
    }
    let deps = [requires("fft", &fft, "0.5")];
    release(&setup.dir, &solvers, "solvers", "1.0.0", &deps);
    let error = setup
        .choose(&[requires("solvers", &solvers, "1")], None)
        .unwrap_err();
    let ResolutionError::NoKnownVersion {
        name: found,
        requirement,
        ..
    } = &error
    else {
        panic!("not the error for no known version: {error:?}");
    };
    assert_eq!((found, requirement.as_str()), (&name("fft"), "^0.5"));
    assert_eq!(error.to_string(), "no version of fft fits ^0.5");
    let expected = [
        "matrix → solvers depends on fft ^0.5".to_string(),
        format!("{} has 3 versions, 0.1.0 to 0.3.4", fft.display()),
    ];
    assert_eq!(error.details(), expected);
    assert_eq!(setup.buffer.text(), "");
}

#[test]
fn no_known_version_fits_when_every_fitting_version_is_skipped() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    for v in ["0.1.0", "0.3.4"] {
        release(&setup.dir, &fft, "fft", v, &[]);
    }
    release_without_package(&setup.dir, &fft, "0.5.0");
    release_without_package(&setup.dir, &fft, "0.5.1");
    let error = setup
        .choose(&[requires("fft", &fft, "0.5")], None)
        .unwrap_err();
    assert!(
        matches!(error, ResolutionError::NoKnownVersion { .. }),
        "{error:?}"
    );
    assert_eq!(error.to_string(), "no version of fft fits ^0.5");
    let expected = [
        "matrix depends on fft ^0.5".to_string(),
        format!("{} has 2 versions, 0.1.0 to 0.3.4", fft.display()),
        "0.5.0 and 0.5.1 fit, but were skipped (see the warnings above)".to_string(),
    ];
    assert_eq!(error.details(), expected);
    let warnings = no_toml_warning(&fft, "0.5.1") + &no_toml_warning(&fft, "0.5.0");
    assert_eq!(setup.buffer.text(), warnings);
}

#[test]
fn a_repository_without_versions_has_no_versions() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    let error = setup
        .choose(&[requires("fft", &fft, "0.5")], None)
        .unwrap_err();
    assert_eq!(error.to_string(), "no version of fft fits ^0.5");
    let expected = [
        "matrix depends on fft ^0.5".to_string(),
        format!("{} has no versions", fft.display()),
    ];
    assert_eq!(error.details(), expected);
}

#[test]
fn a_pre_release_is_chosen_only_when_required() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.2.0", &[]);
    release(&setup.dir, &fft, "fft", "1.3.0-beta.1", &[]);
    let lock = setup.choose(&[requires("fft", &fft, "1.2")], None).unwrap();
    assert_eq!(locked_version(&lock, "fft"), "1.2.0");
    let lock = setup
        .choose(&[requires("fft", &fft, "1.3.0-beta.1")], None)
        .unwrap();
    assert_eq!(locked_version(&lock, "fft"), "1.3.0-beta.1");
    let lock = setup
        .choose(&[requires("fft", &fft, "=1.3.0-beta.1")], None)
        .unwrap();
    assert_eq!(locked_version(&lock, "fft"), "1.3.0-beta.1");
}

#[test]
fn a_locked_version_is_kept_while_it_fits() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    let first = setup.choose(&[requires("fft", &fft, "1")], None).unwrap();
    release(&setup.dir, &fft, "fft", "1.1.0", &[]);
    let again = setup
        .choose(&[requires("fft", &fft, "1")], Some(&first))
        .unwrap();
    assert_eq!(again, first);
    let fresh = setup.choose(&[requires("fft", &fft, "1")], None).unwrap();
    assert_eq!(locked_version(&fresh, "fft"), "1.1.0");
    // A locked version that no longer fits is replaced.
    let moved = setup
        .choose(&[requires("fft", &fft, "1.1")], Some(&first))
        .unwrap();
    assert_eq!(locked_version(&moved, "fft"), "1.1.0");
}

#[test]
fn a_release_with_a_path_dependency_is_skipped_with_its_warning() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "0.3.4", &[]);
    let utils = "utils = { relative-path = \"../utils\" }".to_string();
    release(&setup.dir, &fft, "fft", "0.3.5", &[utils]);
    let lock = setup.choose(&[requires("fft", &fft, "0.3")], None).unwrap();
    assert_eq!(locked_version(&lock, "fft"), "0.3.4");
    let expected = format!(
        "warning: skipping v0.3.5 of {}: its KnapSaC.toml has a path dependency on utils\n",
        fft.display()
    );
    assert_eq!(setup.buffer.text(), expected);
}

#[test]
fn a_skipped_tag_is_warned_about_once_when_the_choice_backtracks() {
    let setup = Setup::new();
    let (c, d, e) = (
        remote(&setup.dir, "c"),
        remote(&setup.dir, "d"),
        remote(&setup.dir, "e"),
    );
    // c 1.2.0 is skipped and c 1.1.0 chosen, then d 1.0.0, which needs e,
    // which has no versions. So the choice goes back to c, without 1.1.0,
    // and goes through 1.2.0 again.
    release(&setup.dir, &c, "c", "1.0.0", &[]);
    release(&setup.dir, &c, "c", "1.1.0", &[requires("d", &d, "1")]);
    setup.dir.new_commit(&c, &[("README", "no package\n")]);
    setup.dir.tag(&c, "v1.2.0", false);
    release(&setup.dir, &d, "d", "1.0.0", &[requires("e", &e, "1")]);
    let lock = setup.choose(&[requires("c", &c, "1")], None).unwrap();
    assert_eq!(locked_version(&lock, "c"), "1.0.0");
    assert_eq!(dependencies(&lock, "matrix"), ["c"]);
    let expected = format!(
        "warning: skipping v1.2.0 of {}: the root has no KnapSaC.toml\n",
        c.display()
    );
    assert_eq!(setup.buffer.text(), expected);
}

#[test]
fn the_project_decides_the_source_and_its_requirements_are_still_checked() {
    let setup = Setup::new();
    let (ours, theirs) = (remote(&setup.dir, "fft"), remote(&setup.dir, "fft2"));
    let solvers = remote(&setup.dir, "solvers");
    for v in ["0.1.0", "0.2.0"] {
        release(&setup.dir, &ours, "fft", v, &[]);
    }
    release(&setup.dir, &theirs, "fft", "0.1.0", &[]);
    release(
        &setup.dir,
        &solvers,
        "solvers",
        "1.0.0",
        &[requires("fft", &theirs, "0.1")],
    );
    let project = [
        requires("fft", &ours, ">=0.1"),
        requires("solvers", &solvers, "1"),
    ];
    let lock = setup.choose(&project, None).unwrap();
    let fft = repository(&lock, "fft");
    assert_eq!(fft.git.as_str(), ours.to_str().unwrap());
    // solvers' requirement ^0.1 is checked against the project's source.
    assert_eq!(locked_version(&lock, "fft"), "0.1.0");
    assert_eq!(dependencies(&lock, "solvers"), ["fft"]);
    assert_eq!(setup.buffer.text(), "");
}

#[test]
fn two_git_urls_for_one_name_are_two_sources() {
    let setup = Setup::new();
    let (fft, other) = (remote(&setup.dir, "fft"), remote(&setup.dir, "fft2"));
    let (solvers, plot) = (remote(&setup.dir, "solvers"), remote(&setup.dir, "plot"));
    release(&setup.dir, &fft, "fft", "0.3.0", &[]);
    release(&setup.dir, &other, "fft", "0.3.0", &[]);
    let solvers_deps = [requires("fft", &fft, "0.3")];
    release(&setup.dir, &solvers, "solvers", "1.0.0", &solvers_deps);
    release(
        &setup.dir,
        &plot,
        "plot",
        "1.0.0",
        &[requires("fft", &other, "0.3")],
    );
    let project = [
        requires("plot", &plot, "1"),
        requires("solvers", &solvers, "1"),
    ];
    let error = setup.choose(&project, None).unwrap_err();
    let ResolutionError::TwoSources { name: found, .. } = &error else {
        panic!("not two sources: {error:?}");
    };
    assert_eq!(found, &name("fft"));
    assert_eq!(error.to_string(), "two sources for package fft");
    let mut expected = vec![
        format!("matrix → solvers depends on fft from {}", fft.display()),
        format!("matrix → plot depends on fft from {}", other.display()),
    ];
    // The sources are in the order of their normalized URLs.
    expected.sort_by_key(|line| line.contains("fft2"));
    expected.push(
        "A build uses one package per name. Declare fft in matrix's KnapSaC.toml to".to_string(),
    );
    expected.push("choose its source.".to_string());
    assert_eq!(error.details(), expected);
}

#[test]
fn two_path_dependencies_with_different_branches_are_two_sources() {
    let setup = Setup::new();
    let plot = remote(&setup.dir, "plot");
    setup
        .dir
        .new_commit(&plot, &[("KnapSaC.toml", &toml("plot", &[]))]);
    git_config(&plot, &["branch", "dev", "HEAD"]);
    setup.path_package("utils", &[git("plot", &plot, "branch = \"main\"")]);
    setup.path_package("viewer", &[git("plot", &plot, "branch = \"dev\"")]);
    let project = [
        "utils = { relative-path = \"../utils\" }".to_string(),
        "viewer = { relative-path = \"../viewer\" }".to_string(),
    ];
    let error = setup.choose(&project, None).unwrap_err();
    let expected = [
        format!(
            "matrix → viewer depends on plot from {}, branch dev",
            plot.display()
        ),
        format!(
            "matrix → utils depends on plot from {}, branch main",
            plot.display()
        ),
        "A build uses one package per name. Declare plot in matrix's KnapSaC.toml to".to_string(),
        "choose its source.".to_string(),
    ];
    assert!(
        matches!(error, ResolutionError::TwoSources { .. }),
        "{error:?}"
    );
    assert_eq!(error.details(), expected);
}

#[test]
fn path_dependencies_are_locked_relative_to_the_project() {
    let setup = Setup::new();
    // helper is declared by utils, relative to utils.
    setup.path_package("helper", &[]);
    setup.path_package(
        "utils",
        &["helper = { relative-path = \"./../helper\" }".to_string()],
    );
    let absolute = setup.dir.path().join("utils");
    let project = [format!(
        "utils = {{ absolute-path = \"{}\" }}",
        absolute.display()
    )];
    let lock = setup.choose(&project, None).unwrap();
    assert_eq!(
        lock.packages[&name("utils")].kind,
        PackageKind::AbsolutePath(absolute.to_str().unwrap().to_string())
    );
    assert_eq!(
        lock.packages[&name("helper")].kind,
        PackageKind::RelativePath("../helper".to_string())
    );
    assert_eq!(dependencies(&lock, "utils"), ["helper"]);
    assert_eq!(dependencies(&lock, "matrix"), ["utils"]);
}

#[test]
fn branch_and_rev_dependencies_are_locked_to_their_commits() {
    let setup = Setup::new();
    let (plot, blas) = (remote(&setup.dir, "plot"), remote(&setup.dir, "blas"));
    setup
        .dir
        .new_commit(&plot, &[("KnapSaC.toml", &toml("plot", &[]))]);
    setup
        .dir
        .new_commit(&blas, &[("KnapSaC.toml", &toml("blas", &[]))]);
    let (plot_commit, blas_commit) = (head(&plot), head(&blas));
    let project = [
        git("blas", &blas, &format!("rev = \"{blas_commit}\"")),
        git("plot", &plot, "branch = \"main\""),
    ];
    let lock = setup.choose(&project, None).unwrap();
    let entry = repository(&lock, "plot");
    assert_eq!(
        entry.reference,
        Reference::Branch(RefName::new("main").unwrap())
    );
    assert_eq!(entry.commit, plot_commit);
    let entry = repository(&lock, "blas");
    assert_eq!(entry.reference, Reference::Rev);
    assert_eq!(entry.commit, blas_commit);
    // The branch stays at its locked commit.
    setup
        .dir
        .new_commit(&plot, &[("KnapSaC.toml", &toml("plot", &[]))]);
    let again = setup.choose(&project, Some(&lock)).unwrap();
    assert_eq!(repository(&again, "plot").commit, plot_commit);
    let fresh = setup.choose(&project, None).unwrap();
    assert_eq!(repository(&fresh, "plot").commit, head(&plot));
}

#[test]
fn a_branch_dependency_with_a_path_dependency_is_an_error() {
    let setup = Setup::new();
    let plot = remote(&setup.dir, "plot");
    let utils = "utils = { relative-path = \"../utils\" }".to_string();
    setup
        .dir
        .new_commit(&plot, &[("KnapSaC.toml", &toml("plot", &[utils]))]);
    let project = [git("plot", &plot, "branch = \"main\"")];
    let error = setup.choose(&project, None).unwrap_err();
    let ResolutionError::Cache(CacheError::UnversionedDependency {
        package,
        revision,
        dependency,
        ..
    }) = &error
    else {
        panic!("not the error for a path dependency: {error:?}");
    };
    assert_eq!(package, &name("plot"));
    assert_eq!(revision, &Revision::Commit(head(&plot)));
    assert_eq!(**dependency, Unversioned::Path(name("utils")));
}

#[test]
fn an_unchecked_requirement_is_warned_about_only_for_a_version_in_the_result() {
    let setup = Setup::new();
    let (solvers, missing) = (remote(&setup.dir, "solvers"), remote(&setup.dir, "missing"));
    setup.path_package("fft", &[]);
    let fft_remote = setup.dir.join("fft-remote");
    // solvers 1.1.0 depends on a package without versions, so it is left.
    let deps = [
        requires("fft", &fft_remote, "^0.4"),
        requires("missing", &missing, "1"),
    ];
    release(
        &setup.dir,
        &solvers,
        "solvers",
        "1.0.0",
        &[requires("fft", &fft_remote, "0.3")],
    );
    release(&setup.dir, &solvers, "solvers", "1.1.0", &deps);
    let project = [
        "fft = { relative-path = \"../fft\" }".to_string(),
        requires("solvers", &solvers, "1"),
    ];
    let lock = setup.choose(&project, None).unwrap();
    assert_eq!(locked_version(&lock, "solvers"), "1.0.0");
    assert_eq!(
        setup.buffer.text(),
        "warning: solvers 1.0.0 requires fft ^0.3, which is not checked: matrix uses fft from ../fft\n"
    );
}

#[test]
fn a_dependency_back_on_the_project_is_the_project_with_a_warning() {
    let setup = Setup::new();
    let solvers = remote(&setup.dir, "solvers");
    let elsewhere = setup.dir.join("matrix-remote");
    let deps = [requires("matrix", &elsewhere, "2.0")];
    release(&setup.dir, &solvers, "solvers", "1.0.0", &deps);
    let lock = setup
        .choose(&[requires("solvers", &solvers, "1")], None)
        .unwrap();
    assert_eq!(dependencies(&lock, "solvers"), ["matrix"]);
    assert_eq!(lock.packages.len(), 2);
    assert_eq!(
        setup.buffer.text(),
        "warning: solvers 1.0.0 requires matrix ^2.0, which is not checked: matrix is the project\n"
    );
}

#[test]
fn a_dependency_from_the_index_reads_the_index_first() {
    let setup = Setup::new();
    let error = setup
        .choose(&["fft = \"0.3\"".to_string()], None)
        .unwrap_err();
    let ResolutionError::Index(index_error) = &error else {
        panic!("not the error of the index: {error:?}");
    };
    let IndexError::FileAccess(FileAccessError::Io { path, source, .. }) = index_error.as_ref()
    else {
        panic!("not the error of a missing index: {index_error:?}");
    };
    assert_eq!(
        (path, source.kind()),
        (&setup.dir.join("index.toml"), io::ErrorKind::NotFound)
    );
}

/// Writes the package index `index.toml` with `entries`, one per line.
fn write_index(setup: &Setup, entries: &[String]) {
    let lines: String = entries.iter().map(|line| format!("{line}\n")).collect();
    setup
        .dir
        .file("index.toml", &format!("version = 1\n\n[packages]\n{lines}"));
}

/// The entry of the index for `name` in the repository `remote`.
fn listed(name: &str, remote: &Path) -> String {
    format!("{name} = {{ git = \"{}\" }}", remote.display())
}

#[test]
fn a_package_that_the_index_does_not_list_is_an_error() {
    let setup = Setup::new();
    write_index(&setup, &[]);
    let error = setup
        .choose(&["fft = \"0.3\"".to_string()], None)
        .unwrap_err();
    let ResolutionError::NotInIndex { name: found, .. } = &error else {
        panic!("not the error for a package that is not in the index: {error:?}");
    };
    assert_eq!(found, &name("fft"));
    assert_eq!(
        error.to_string(),
        format!(
            "package fft is not in the package index ({})",
            setup.dir.join("index.toml").display()
        )
    );
    assert_eq!(
        error.details(),
        [
            "matrix depends on fft ^0.3",
            "To use a package from a Git repository, give its URL:",
            "  fft = { git = \"https://…\", version = \"0.3\" }",
        ]
    );
}

#[test]
fn a_package_from_the_index_is_found_at_the_url_that_the_index_gives() {
    let setup = Setup::new();
    let fft = remote(&setup.dir, "fft");
    release(&setup.dir, &fft, "fft", "0.3.2", &[]);
    write_index(&setup, &[listed("fft", &fft)]);
    let lock = setup.choose(&["fft = \"0.3\"".to_string()], None).unwrap();
    let fft_locked = repository(&lock, "fft");
    assert_eq!(fft_locked.source, Source::Index);
    assert_eq!(fft_locked.git.as_str(), fft.to_str().unwrap());
    assert_eq!(locked_version(&lock, "fft"), "0.3.2");
}

#[test]
fn a_package_from_the_index_and_a_git_dependency_on_its_url_are_one_source() {
    let setup = Setup::new();
    let (fft, solvers) = (remote(&setup.dir, "fft"), remote(&setup.dir, "solvers"));
    release(&setup.dir, &fft, "fft", "1.0.0", &[]);
    release(&setup.dir, &fft, "fft", "1.1.0", &[]);
    release(
        &setup.dir,
        &solvers,
        "solvers",
        "1.0.0",
        &[requires("fft", &fft, "=1.0.0")],
    );
    write_index(&setup, &[listed("fft", &fft)]);
    let project = [
        "fft = \"1\"".to_string(),
        requires("solvers", &solvers, "1"),
    ];
    let lock = setup.choose(&project, None).unwrap();
    assert_eq!(lock.packages.len(), 3);
    // The requirement of solvers applies to the package from the index.
    assert_eq!(locked_version(&lock, "fft"), "1.0.0");
    assert_eq!(repository(&lock, "fft").source, Source::Index);
    assert_eq!(setup.buffer.text(), "");
}

#[test]
fn a_package_from_the_index_and_a_git_dependency_on_another_url_are_two_sources() {
    let setup = Setup::new();
    let (fft, other, solvers, plot) = (
        remote(&setup.dir, "fft"),
        remote(&setup.dir, "other-fft"),
        remote(&setup.dir, "solvers"),
        remote(&setup.dir, "plot"),
    );
    release(&setup.dir, &fft, "fft", "0.3.0", &[]);
    release(&setup.dir, &other, "fft", "0.3.0", &[]);
    release(
        &setup.dir,
        &solvers,
        "solvers",
        "1.0.0",
        &["fft = \"0.3\"".to_string()],
    );
    release(
        &setup.dir,
        &plot,
        "plot",
        "1.0.0",
        &[requires("fft", &other, "0.3")],
    );
    write_index(&setup, &[listed("fft", &fft)]);
    let project = [
        requires("plot", &plot, "1"),
        requires("solvers", &solvers, "1"),
    ];
    let error = setup.choose(&project, None).unwrap_err();
    assert!(
        matches!(error, ResolutionError::TwoSources { .. }),
        "{error:?}"
    );
    assert_eq!(error.to_string(), "two sources for package fft");
    // The sources are in the order of their normalized URLs.
    assert_eq!(
        error.details(),
        [
            format!(
                "matrix → solvers depends on fft from the index ({})",
                fft.display()
            ),
            format!("matrix → plot depends on fft from {}", other.display()),
            "A build uses one package per name. Declare fft in matrix's KnapSaC.toml to"
                .to_string(),
            "choose its source.".to_string(),
        ]
    );
}

#[test]
fn a_release_with_a_requirement_that_is_not_valid_is_skipped_with_its_warning() {
    let setup = Setup::new();
    let (fft, blas) = (remote(&setup.dir, "fft"), remote(&setup.dir, "blas"));
    release(&setup.dir, &fft, "fft", "0.3.4", &[]);
    release(
        &setup.dir,
        &fft,
        "fft",
        "0.3.5",
        &[requires("blas", &blas, "one")],
    );
    let lock = setup.choose(&[requires("fft", &fft, "0.3")], None).unwrap();
    assert_eq!(locked_version(&lock, "fft"), "0.3.4");
    let text = setup.buffer.text();
    let start = format!(
        "warning: skipping v0.3.5 of {}: the root KnapSaC.toml is not valid: ",
        fft.display()
    );
    assert!(text.starts_with(&start), "{text}");
    assert!(
        text.contains("line 8: invalid `dependencies.blas.version`: `one` is not a valid version requirement: "),
        "{text}"
    );
    assert_eq!(text.lines().count(), 1, "{text}");
}

/// Packages in memory, for the property test: the dependencies of each
/// version of each package, as names and requirements, and the versions
/// that are skipped.
#[derive(Debug, Clone)]
struct Universe {
    packages: BTreeMap<String, BTreeMap<Version, Vec<(String, String)>>>,
    skipped: BTreeSet<(String, Version)>,
    project: Vec<(String, String)>,
}

/// The URL of the package `name` in a [`Universe`].
fn universe_url(name: &str) -> String {
    format!("https://example.com/{name}.git")
}

/// The `KnapSaC.toml` lines of `dependencies` in a [`Universe`].
fn universe_lines(dependencies: &[(String, String)]) -> Vec<String> {
    dependencies
        .iter()
        .map(|(name, requirement)| {
            format!(
                "{name} = {{ git = \"{}\", version = \"{requirement}\" }}",
                universe_url(name)
            )
        })
        .collect()
}

impl Repositories for Universe {
    fn versions(&self, _: &GitUrl, name: &PackageName) -> Result<Vec<Version>, ResolutionError> {
        Ok(self
            .packages
            .get(name.as_str())
            .map(|versions| versions.keys().cloned().collect())
            .unwrap_or_default())
    }

    fn try_version(
        &self,
        url: &GitUrl,
        name: &PackageName,
        version: &Version,
    ) -> Result<Option<Rc<GitPackage>>, ResolutionError> {
        if self.skipped.contains(&(name.to_string(), version.clone())) {
            return Ok(None);
        }
        let dependencies = &self.packages[name.as_str()][version];
        let text = toml(name.as_str(), &universe_lines(dependencies));
        let package = Configuration::parse(&text, Path::new("KnapSaC.toml"))
            .unwrap()
            .package
            .unwrap();
        Ok(Some(Rc::new(GitPackage {
            url: url.clone(),
            revision: Revision::Tag {
                tag: RefName::new(&format!("v{version}")).unwrap(),
                commit: Commit::new(&"a".repeat(40)).unwrap(),
            },
            dir: PackagePath::new(".").unwrap(),
            package,
        })))
    }

    fn is_skipped(&self, _: &GitUrl, name: &PackageName, version: &Version) -> bool {
        self.skipped.contains(&(name.to_string(), version.clone()))
    }

    fn check_locked_tag(
        &self,
        _: &GitUrl,
        _: &PackageName,
        _: &Version,
        _: &RefName,
        _: &Commit,
    ) -> Result<(), ResolutionError> {
        unreachable!("a universe is chosen without a lock file")
    }

    fn branch_commit(&self, _: &GitUrl, _: &RefName) -> Result<Commit, ResolutionError> {
        unreachable!("a universe has no branches")
    }

    fn at_commit(
        &self,
        _: &GitUrl,
        _: &PackageName,
        _: &Commit,
    ) -> Result<GitPackage, ResolutionError> {
        unreachable!("a universe has no branches")
    }

    fn index(&self) -> Result<&Index, ResolutionError> {
        unreachable!("a universe has no packages from the index")
    }

    fn index_location(&self) -> String {
        unreachable!("a universe has no packages from the index")
    }
}

impl Universe {
    /// Whether `requirements` fit the versions in `chosen`.
    fn fits(&self, chosen: &BTreeMap<&str, &Version>, requirements: &[(String, String)]) -> bool {
        requirements.iter().all(|(name, requirement)| {
            let requirement = VersionReq::parse(requirement).unwrap();
            chosen
                .get(name.as_str())
                .is_some_and(|version| requirement.matches(version))
        })
    }

    /// Whether some choice of versions that are not skipped fits all
    /// requirements, by trying every choice.
    fn has_solution(&self) -> bool {
        let names: Vec<&String> = self.packages.keys().collect();
        let options: Vec<Vec<Option<&Version>>> = names
            .iter()
            .map(|name| {
                let mut options = vec![None];
                for version in self.packages[*name].keys() {
                    if !self.skipped.contains(&((*name).clone(), version.clone())) {
                        options.push(Some(version));
                    }
                }
                options
            })
            .collect();
        let mut indexes = vec![0; names.len()];
        loop {
            let chosen: BTreeMap<&str, &Version> = names
                .iter()
                .zip(&indexes)
                .enumerate()
                .filter_map(|(position, (name, index))| {
                    Some((name.as_str(), options[position][*index]?))
                })
                .collect();
            let fits = self.fits(&chosen, &self.project)
                && chosen
                    .iter()
                    .all(|(name, version)| self.fits(&chosen, &self.packages[*name][*version]));
            if fits {
                return true;
            }
            // The next choice.
            let mut position = 0;
            loop {
                if position == indexes.len() {
                    return false;
                }
                indexes[position] += 1;
                if indexes[position] < options[position].len() {
                    break;
                }
                indexes[position] = 0;
                position += 1;
            }
        }
    }
}

/// The names of the packages in a [`universe`].
const NAMES: [&str; 4] = ["a", "b", "c", "d"];

/// A universe of four packages, with a few versions each and requirements
/// on each other, and a project that depends on some of them.
fn universe() -> impl Strategy<Value = Universe> {
    let names = NAMES;
    let versions = ["0.1.0", "1.0.0", "1.1.0", "1.2.0-beta.1", "2.0.0"];
    let dependencies = proptest::collection::vec(dependency_strategy(), 0..3);
    let package = proptest::collection::btree_map(
        (0..versions.len()).prop_map(move |v| Version::parse(versions[v]).unwrap()),
        (dependencies, proptest::bool::weighted(0.2)),
        1..5,
    );
    (
        proptest::collection::vec(package, names.len()),
        proptest::collection::vec(dependency_strategy(), 1..3),
    )
        .prop_map(move |(packages, project)| {
            let mut universe = Universe {
                packages: BTreeMap::new(),
                skipped: BTreeSet::new(),
                project: Vec::new(),
            };
            for (name, versions) in names.iter().zip(packages) {
                let mut kept = BTreeMap::new();
                for (version, (dependencies, skipped)) in versions {
                    // No package depends on itself, and each name once.
                    let mut seen = BTreeSet::new();
                    let dependencies = dependencies
                        .into_iter()
                        .filter(|(n, _)| n != name && seen.insert(n.clone()))
                        .collect();
                    if skipped {
                        universe.skipped.insert((name.to_string(), version.clone()));
                    }
                    kept.insert(version, dependencies);
                }
                universe.packages.insert(name.to_string(), kept);
            }
            let mut seen = BTreeSet::new();
            universe.project = project
                .into_iter()
                .filter(|(n, _)| seen.insert(n.clone()))
                .collect();
            universe
        })
}

/// A dependency in a [`universe`]: a name and a requirement.
fn dependency_strategy() -> impl Strategy<Value = (String, String)> {
    let names = NAMES;
    let requirements = ["^1", "^0.1", ">=1.1", "=1.2.0-beta.1", "<2", "*", "~1.0"];
    (0..names.len(), 0..requirements.len())
        .prop_map(move |(n, r)| (names[n].to_string(), requirements[r].to_string()))
}

proptest! {
    #![proptest_config(crate::testing::proptest_config::config())]

    #[test]
    fn every_choice_fits_all_requirements(universe in universe()) {
        let project_toml = toml("matrix", &universe_lines(&universe.project));
        let project = Configuration::parse(&project_toml, Path::new("/matrix/KnapSaC.toml"))
            .unwrap()
            .package
            .unwrap();
        let result = choose_with(&universe, Path::new("/matrix"), &project, Keep::Nothing, &no_output());
        match result {
            Ok(lock) => {                let chosen: BTreeMap<String, Version> = lock
                    .packages
                    .iter()
                    .filter(|(name, _)| name.as_str() != "matrix")
                    .map(|(name, package)| {
                        let PackageKind::Repository(repository) = &package.kind else {
                            panic!("{name} is not from Git");
                        };
                        let Reference::Version { version, .. } = &repository.reference else {
                            panic!("{name} has no version");
                        };
                        (name.to_string(), version.clone())
                    })
                    .collect();
                let chosen_refs: BTreeMap<&str, &Version> =
                    chosen.iter().map(|(n, v)| (n.as_str(), v)).collect();
                prop_assert!(universe.fits(&chosen_refs, &universe.project));
                for (name, version) in &chosen {
                    prop_assert!(!universe.skipped.contains(&(name.clone(), version.clone())));
                    let requirements = &universe.packages[name][version];
                    prop_assert!(universe.fits(&chosen_refs, requirements));
                    let names: Vec<String> =
                        requirements.iter().map(|(n, _)| n.clone()).collect::<BTreeSet<_>>().into_iter().collect();
                    prop_assert_eq!(dependencies(&lock, name), names);
                }
            }
            Err(ResolutionError::Conflict { details, .. }) => {
                prop_assert!(!universe.has_solution());
                prop_assert!(details.last().is_some_and(|line| line.starts_with("So matrix cannot use ")));
            }
            Err(ResolutionError::NoKnownVersion { .. }) => prop_assert!(!universe.has_solution()),
            Err(error) => prop_assert!(false, "unexpected error: {error:?}"),
        }
    }
}
