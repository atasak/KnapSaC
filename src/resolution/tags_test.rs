use std::path::{Path, PathBuf};

use proptest::prelude::*;
use semver::Version;

use crate::cache::{Cache, Revision};
use crate::file_access::git::git_command;
use crate::git::{Git, run_git};
use crate::git_test::{calls, rev_parse, stand_in};
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::PackageName;
use crate::output::{Output, Verbosity};
use crate::resolution::ResolutionError;
use crate::resolution::tags::{Releases, TagForm, tag_version};
use crate::testing::{OutputBuffer, TestDir};

fn name(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn url(path: &Path) -> GitUrl {
    GitUrl::new(path.to_str().unwrap()).unwrap()
}

/// A valid `KnapSaC.toml` of the package `name`, followed by `more`.
fn toml(name: &str, more: &str) -> String {
    format!("[package]\nname = \"{name}\"\n\n[library]\ndirs = \"src\"\n{more}")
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

/// Commits `files` on top of `remote`, and gives the commit each tag of
/// `tags`.
fn release(dir: &TestDir, remote: &Path, tags: &[&str], files: &[(&str, &str)]) {
    dir.new_commit(remote, files);
    for tag in tags {
        dir.tag(remote, tag, false);
    }
}

/// What a test needs for [`Releases`]: the cache and the output, whose
/// messages are kept.
struct Setup {
    dir: TestDir,
    buffer: OutputBuffer,
    output: Output,
}

impl Setup {
    fn new() -> Self {
        let buffer = OutputBuffer::default();
        let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
        Setup {
            dir: TestDir::new(),
            buffer,
            output,
        }
    }

    fn cache(&self) -> Cache {
        Cache::open(&self.dir.path().join("cache"), &self.output).unwrap()
    }
}

/// The warning for skipping `tag` of `remote` because of `reason`.
fn skipping(tag: &str, remote: &Path, reason: &str) -> String {
    format!(
        "warning: skipping {tag} of {}: {reason}\n",
        remote.display()
    )
}

#[test]
fn both_forms_of_tags_give_versions_and_other_tags_are_ignored() {
    let setup = Setup::new();
    let remote = remote(&setup.dir, "fft");
    let tags = [
        "fft-v1.0.0",
        "v1.1.0",
        "v1.2",
        "1.3.0",
        "v1.4.0+linux",
        "fft-v1.4.1+linux",
        "blas-v2.0.0",
        "v1.5.0-beta.1",
        "fft2d-v3.0.0",
        "release",
    ];
    release(
        &setup.dir,
        &remote,
        &tags,
        &[("KnapSaC.toml", &toml("fft", ""))],
    );
    let git = Git::new(&setup.output);
    let cache = setup.cache();
    let releases = Releases::new(&git, &cache, &setup.output);
    let versions = releases.versions(&url(&remote), &name("fft")).unwrap();
    let found: Vec<String> = versions.keys().map(Version::to_string).collect();
    assert_eq!(found, ["1.0.0", "1.1.0", "1.5.0-beta.1"]);
    let tags = &versions[&version("1.0.0")];
    assert_eq!(tags.named.as_ref().unwrap().name.as_str(), "fft-v1.0.0");
    assert_eq!(tags.root, None);
    let tags = &versions[&version("1.1.0")];
    assert_eq!(tags.named, None);
    assert_eq!(tags.root.as_ref().unwrap().name.as_str(), "v1.1.0");
    assert_eq!(setup.buffer.text(), "");
}

#[test]
fn a_version_is_found_through_its_manifest_entry() {
    let setup = Setup::new();
    let remote = remote(&setup.dir, "numerics");
    let files = [
        ("KnapSaC.toml", "[packages]\nblas = \"libs/blas\"\n"),
        ("libs/blas/KnapSaC.toml", &toml("blas", "")),
    ];
    release(&setup.dir, &remote, &["blas-v1.4.1"], &files);
    let git = Git::new(&setup.output);
    let cache = setup.cache();
    let releases = Releases::new(&git, &cache, &setup.output);
    let package = releases
        .try_version(&url(&remote), &name("blas"), &version("1.4.1"))
        .unwrap()
        .unwrap();
    assert_eq!(package.dir.as_str(), "libs/blas");
    assert_eq!(package.package.name, name("blas"));
    assert!(!releases.is_skipped(&url(&remote), &name("blas"), &version("1.4.1")));
    assert_eq!(setup.buffer.text(), "");
}

#[test]
fn a_version_without_a_knapsac_toml_is_skipped_with_a_warning() {
    let setup = Setup::new();
    let remote = remote(&setup.dir, "fft");
    release(&setup.dir, &remote, &["v0.3.4"], &[("README", "fft\n")]);
    let git = Git::new(&setup.output);
    let cache = setup.cache();
    let releases = Releases::new(&git, &cache, &setup.output);
    let (url, fft, v0_3_4) = (url(&remote), name("fft"), version("0.3.4"));
    assert!(!releases.is_skipped(&url, &fft, &v0_3_4));
    assert_eq!(releases.try_version(&url, &fft, &v0_3_4).unwrap(), None);
    assert!(releases.is_skipped(&url, &fft, &v0_3_4));
    let expected = skipping("v0.3.4", &remote, "the root has no KnapSaC.toml");
    assert_eq!(setup.buffer.text(), expected);
}

#[test]
fn a_root_tag_of_another_root_package_is_skipped_without_a_warning() {
    let setup = Setup::new();
    let remote = remote(&setup.dir, "numerics");
    release(
        &setup.dir,
        &remote,
        &["v1.0.0"],
        &[("KnapSaC.toml", &toml("blas", ""))],
    );
    // A package in a directory has no versions from `v<version>` tags either.
    let files = [
        ("KnapSaC.toml", "[packages]\nfft = \"libs/fft\"\n"),
        ("libs/fft/KnapSaC.toml", &toml("fft", "")),
    ];
    release(&setup.dir, &remote, &["v1.1.0"], &files);
    let git = Git::new(&setup.output);
    let cache = setup.cache();
    let releases = Releases::new(&git, &cache, &setup.output);
    let (url, fft) = (url(&remote), name("fft"));
    assert_eq!(
        releases.try_version(&url, &fft, &version("1.0.0")).unwrap(),
        None
    );
    assert_eq!(
        releases.try_version(&url, &fft, &version("1.1.0")).unwrap(),
        None
    );
    assert!(releases.is_skipped(&url, &fft, &version("1.1.0")));
    // The tags are versions of the packages in the root.
    let blas = releases.try_version(&url, &name("blas"), &version("1.0.0"));
    assert_eq!(blas.unwrap().unwrap().dir.as_str(), ".");
    assert_eq!(setup.buffer.text(), "");
}

#[test]
fn a_root_tag_with_a_root_file_that_is_not_valid_is_skipped_with_a_warning() {
    let setup = Setup::new();
    let remote = remote(&setup.dir, "fft");
    release(
        &setup.dir,
        &remote,
        &["v1.0.0"],
        &[("KnapSaC.toml", "[package]\n")],
    );
    let git = Git::new(&setup.output);
    let cache = setup.cache();
    let releases = Releases::new(&git, &cache, &setup.output);
    let result = releases.try_version(&url(&remote), &name("fft"), &version("1.0.0"));
    assert_eq!(result.unwrap(), None);
    let text = setup.buffer.text();
    let start = format!(
        "warning: skipping v1.0.0 of {}: the root KnapSaC.toml is not valid: ",
        remote.display()
    );
    assert!(text.starts_with(&start), "{text}");
    assert_eq!(text.lines().count(), 1, "{text}");
}

#[test]
fn a_named_tag_without_its_package_is_skipped_with_a_warning() {
    let setup = Setup::new();
    let remote = remote(&setup.dir, "numerics");
    let files = [
        ("KnapSaC.toml", "[packages]\nfft = \"libs/fft\"\n"),
        ("libs/fft/KnapSaC.toml", &toml("fft", "")),
    ];
    release(&setup.dir, &remote, &["fft2d-v0.3.3"], &files);
    let git = Git::new(&setup.output);
    let cache = setup.cache();
    let releases = Releases::new(&git, &cache, &setup.output);
    let result = releases.try_version(&url(&remote), &name("fft2d"), &version("0.3.3"));
    assert_eq!(result.unwrap(), None);
    let expected = skipping(
        "fft2d-v0.3.3",
        &remote,
        "the root KnapSaC.toml does not list fft2d",
    );
    assert_eq!(setup.buffer.text(), expected);
}

#[test]
fn a_release_with_a_path_or_branch_dependency_is_skipped_with_a_warning() {
    let setup = Setup::new();
    let remote = remote(&setup.dir, "fft");
    let path = toml(
        "fft",
        "\n[dependencies]\nutils = { relative-path = \"../utils\" }\n",
    );
    release(&setup.dir, &remote, &["v0.3.5"], &[("KnapSaC.toml", &path)]);
    let branch = toml(
        "fft",
        "\n[dependencies]\nplot = { git = \"https://github.com/someone/plot.git\", branch = \"main\" }\n",
    );
    release(
        &setup.dir,
        &remote,
        &["fft-v0.3.6"],
        &[("KnapSaC.toml", &branch)],
    );
    let rev = toml(
        "fft",
        &format!(
            "\n[dependencies]\nblas = {{ git = \"https://gitlab.com/sac/numerics.git\", rev = \"{}\" }}\n",
            "a".repeat(40)
        ),
    );
    release(
        &setup.dir,
        &remote,
        &["fft-v0.3.7"],
        &[("KnapSaC.toml", &rev)],
    );
    let git = Git::new(&setup.output);
    let cache = setup.cache();
    let releases = Releases::new(&git, &cache, &setup.output);
    let (url, fft) = (url(&remote), name("fft"));
    for tried in ["0.3.5", "0.3.6", "0.3.7"] {
        assert_eq!(
            releases.try_version(&url, &fft, &version(tried)).unwrap(),
            None
        );
    }
    let expected = [
        skipping(
            "v0.3.5",
            &remote,
            "its KnapSaC.toml has a path dependency on utils",
        ),
        skipping(
            "fft-v0.3.6",
            &remote,
            "its KnapSaC.toml has a dependency on a branch of plot",
        ),
        skipping(
            "fft-v0.3.7",
            &remote,
            "its KnapSaC.toml has a dependency on a commit of blas",
        ),
    ];
    assert_eq!(setup.buffer.text(), expected.concat());
}

#[test]
fn a_root_tag_of_a_package_in_a_directory_with_a_path_dependency_is_skipped_without_a_warning() {
    let setup = Setup::new();
    let remote = remote(&setup.dir, "numerics");
    let fft = toml(
        "fft",
        "\n[dependencies]\nutils = { relative-path = \"../utils\" }\n",
    );
    let files = [
        ("KnapSaC.toml", "[packages]\nfft = \"libs/fft\"\n"),
        ("libs/fft/KnapSaC.toml", &fft),
    ];
    release(&setup.dir, &remote, &["v1.0.0"], &files);
    let git = Git::new(&setup.output);
    let cache = setup.cache();
    let releases = Releases::new(&git, &cache, &setup.output);
    let result = releases.try_version(&url(&remote), &name("fft"), &version("1.0.0"));
    assert_eq!(result.unwrap(), None);
    assert_eq!(setup.buffer.text(), "");
}

#[test]
fn two_tags_of_one_version_on_different_commits_are_an_error_only_when_tried() {
    let setup = Setup::new();
    let remote = remote(&setup.dir, "fft");
    let files = [("KnapSaC.toml", &*toml("fft", ""))];
    release(&setup.dir, &remote, &["v1.2.3"], &files);
    let root_commit = rev_parse(&remote, "HEAD");
    release(&setup.dir, &remote, &["fft-v1.2.3", "v1.3.0"], &files);
    let named_commit = rev_parse(&remote, "HEAD");
    let git = Git::new(&setup.output);
    let cache = setup.cache();
    let releases = Releases::new(&git, &cache, &setup.output);
    let (url, fft) = (url(&remote), name("fft"));
    // Listing the versions and trying another one does not check it.
    assert_eq!(releases.versions(&url, &fft).unwrap().len(), 2);
    assert!(
        releases
            .try_version(&url, &fft, &version("1.3.0"))
            .unwrap()
            .is_some()
    );
    match releases.try_version(&url, &fft, &version("1.2.3")) {
        Err(error @ ResolutionError::TwoTags { .. }) => {
            assert_eq!(
                error.to_string(),
                format!("two tags give version 1.2.3 of fft in {}", remote.display())
            );
            assert_eq!(
                error.details(),
                [
                    format!("v1.2.3      at {root_commit}"),
                    format!("fft-v1.2.3  at {named_commit}"),
                    "Ask the maintainer of fft to remove one of them.".to_string(),
                ]
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn two_tags_on_different_commits_are_one_version_if_only_one_is_valid() {
    let setup = Setup::new();
    let remote = remote(&setup.dir, "numerics");
    // The `v1.2.3` tag is a version of the package in the root, not of fft.
    release(
        &setup.dir,
        &remote,
        &["v1.2.3"],
        &[("KnapSaC.toml", &toml("blas", ""))],
    );
    release(
        &setup.dir,
        &remote,
        &["fft-v1.2.3"],
        &[("KnapSaC.toml", &toml("fft", ""))],
    );
    let git = Git::new(&setup.output);
    let cache = setup.cache();
    let releases = Releases::new(&git, &cache, &setup.output);
    let package = releases
        .try_version(&url(&remote), &name("fft"), &version("1.2.3"))
        .unwrap()
        .unwrap();
    match &package.revision {
        Revision::Tag { tag, .. } => assert_eq!(tag.as_str(), "fft-v1.2.3"),
        other => panic!("{other:?}"),
    }
    assert_eq!(setup.buffer.text(), "");
}

#[test]
fn both_forms_on_one_commit_give_the_named_tag() {
    let setup = Setup::new();
    let remote = remote(&setup.dir, "fft");
    let files = [("KnapSaC.toml", &*toml("fft", ""))];
    release(&setup.dir, &remote, &["v1.2.3", "fft-v1.2.3"], &files);
    let git = Git::new(&setup.output);
    let cache = setup.cache();
    let releases = Releases::new(&git, &cache, &setup.output);
    let package = releases
        .try_version(&url(&remote), &name("fft"), &version("1.2.3"))
        .unwrap()
        .unwrap();
    match &package.revision {
        Revision::Tag { tag, commit } => {
            assert_eq!(tag.as_str(), "fft-v1.2.3");
            assert_eq!(*commit, rev_parse(&remote, "HEAD"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_skipped_tag_is_warned_about_once() {
    let setup = Setup::new();
    let remote = remote(&setup.dir, "numerics");
    release(
        &setup.dir,
        &remote,
        &["v0.3.4"],
        &[("README", "numerics\n")],
    );
    let git = Git::new(&setup.output);
    let cache = setup.cache();
    let releases = Releases::new(&git, &cache, &setup.output);
    let url = url(&remote);
    // Trying the version again, also for another package of the
    // repository, which the tag could be a version of, warns only once.
    for package in ["fft", "fft", "blas"] {
        let result = releases.try_version(&url, &name(package), &version("0.3.4"));
        assert_eq!(result.unwrap(), None);
    }
    let expected = skipping("v0.3.4", &remote, "the root has no KnapSaC.toml");
    assert_eq!(setup.buffer.text(), expected);
}

#[test]
fn the_tags_of_a_repository_are_listed_once_per_command() {
    let setup = Setup::new();
    let remote = remote(&setup.dir, "numerics");
    let files = [
        (
            "KnapSaC.toml",
            "[packages]\nfft = \"fft\"\nblas = \"blas\"\n",
        ),
        ("fft/KnapSaC.toml", &toml("fft", "")),
        ("blas/KnapSaC.toml", &toml("blas", "")),
    ];
    release(&setup.dir, &remote, &["fft-v1.0.0", "blas-v1.0.0"], &files);
    let (program, log) = stand_in(&setup.dir, "git", "git version 2.40.0");
    let git = Git::new(&setup.output).with_program(program);
    let cache = setup.cache();
    let releases = Releases::new(&git, &cache, &setup.output);
    let url = url(&remote);
    for package in ["fft", "blas"] {
        assert_eq!(releases.versions(&url, &name(package)).unwrap().len(), 1);
        let found = releases.try_version(&url, &name(package), &version("1.0.0"));
        assert!(found.unwrap().is_some());
    }
    let listed = calls(&log)
        .iter()
        .filter(|call| call.contains("ls-remote"))
        .count();
    assert_eq!(listed, 1);
}

proptest! {
    #![proptest_config(crate::testing::proptest_config::config())]

    #[test]
    fn a_tag_gives_its_version_in_both_forms(
        major in 0u64..1000,
        minor in 0u64..1000,
        patch in 0u64..1000,
        pre in proptest::option::of("[a-z]{1,8}(\\.[1-9][0-9]{0,2})?"),
    ) {
        let mut text = format!("{major}.{minor}.{patch}");
        if let Some(pre) = pre {
            text = format!("{text}-{pre}");
        }
        let expected = Version::parse(&text).unwrap();
        let fft = name("fft");
        prop_assert_eq!(
            tag_version(&format!("fft-v{text}"), &fft),
            Some((TagForm::Named, expected.clone()))
        );
        prop_assert_eq!(
            tag_version(&format!("v{text}"), &fft),
            Some((TagForm::Root, expected))
        );
        prop_assert_eq!(tag_version(&format!("fft2d-v{text}"), &fft), None);
        prop_assert_eq!(tag_version(&text, &fft), None);
        prop_assert_eq!(tag_version(&format!("v{text}+build"), &fft), None);
    }
}
