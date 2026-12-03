use std::path::{Path, PathBuf};

use crate::cache::keys::RepoKey;
use crate::cache::manifest_test::{
    add_version, assert_nothing_left, remote, remote_with_submodules, set_old, url,
};
use crate::cache::package::{GitPackage, Invalid, Lookup, NotInVersion};
use crate::cache::{Cache, CacheError, Entry, PartKind, Revision, Unversioned, Use};
use crate::file_access;
use crate::git::{Git, GitError};
use crate::git_test::{calls, stand_in};
use crate::manifest::configuration::{Configuration, Dependency, GitReference};
use crate::manifest::identifiers::{Commit, PackageName, RefName};
use crate::project::dependency::path_package;
use crate::testing::{TestDir, no_output};

const LIBRARY: &str = "\n[library]\ndirs = \"src\"\n";

/// A valid `KnapSaC.toml` of the package `name`, followed by `more`.
fn toml(name: &str, more: &str) -> String {
    format!("[package]\nname = \"{name}\"\n{LIBRARY}{more}")
}

fn name(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

fn tag(tag: &str, commit: &Commit) -> Revision {
    Revision::Tag {
        tag: RefName::new(tag).unwrap(),
        commit: commit.clone(),
    }
}

fn open(dir: &TestDir) -> Cache {
    Cache::open(&dir.path().join("cache"), &no_output()).unwrap()
}

/// Looks up `package` in `remote` at `revision`.
fn lookup(
    cache: &Cache,
    remote: &Path,
    revision: &Revision,
    package: &str,
) -> Result<Lookup, CacheError> {
    let output = no_output();
    cache.git_package(
        &Git::new(&output),
        &url(remote),
        revision,
        &name(package),
        &output,
    )
}

/// The package that `lookup` finds.
fn found(lookup: Result<Lookup, CacheError>) -> GitPackage {
    match lookup {
        Ok(Lookup::Found(package)) => *package,
        other => panic!("{other:?}"),
    }
}

/// The reason why `lookup` does not find the package.
fn not_in_version(lookup: Result<Lookup, CacheError>) -> NotInVersion {
    match lookup {
        Ok(Lookup::NotInVersion(reason)) => reason,
        other => panic!("{other:?}"),
    }
}

fn source(cache: &Cache, package: &GitPackage) -> PathBuf {
    let output = no_output();
    cache
        .git_source(&Git::new(&output), package, &output)
        .unwrap()
}

fn source_entry(cache: &Cache, remote: &Path, commit: &Commit) -> PathBuf {
    cache.entry_path(&Entry::source(&RepoKey::new(&url(remote)), commit))
}

#[test]
fn each_kind_of_dependency() {
    let dir = TestDir::new();
    let (fft, fft_commit) = remote(
        &dir,
        "fft",
        &[("KnapSaC.toml", &toml("fft", "")), ("src/Fft.sac", "")],
        &[],
    );
    let (plot, _) = remote(&dir, "plot", &[("KnapSaC.toml", &toml("plot", ""))], &[]);
    let plot_main = add_version(
        &dir,
        &plot,
        "v1.1.0",
        &[(
            "KnapSaC.toml",
            &toml("plot", "\n[dependencies]\nfft = \"1\"\n"),
        )],
        &[],
        &[],
    );
    let (blas, blas_commit) = remote(
        &dir,
        "numerics",
        &[
            ("KnapSaC.toml", "[packages]\nblas = \"libs/blas\"\n"),
            ("libs/blas/KnapSaC.toml", &toml("blas", "")),
        ],
        &[],
    );
    let utils = dir.dir("utils");
    file_access::write(&utils.join("KnapSaC.toml"), toml("utils", "")).unwrap();
    let tools = dir.dir("tools");
    file_access::write(&tools.join("KnapSaC.toml"), toml("tools", "")).unwrap();
    let project = dir.dir("project");
    let text = toml(
        "matrix",
        &format!(
            "\n[dependencies]\n\
             fft = {{ git = \"{}\", version = \"1\" }}\n\
             plot = {{ git = \"{}\", branch = \"main\" }}\n\
             blas = {{ git = \"{}\", rev = \"{blas_commit}\" }}\n\
             utils = {{ relative-path = \"../utils\" }}\n\
             tools = {{ absolute-path = \"{}\" }}\n",
            fft.display(),
            plot.display(),
            blas.display(),
            tools.display(),
        ),
    );
    let configuration = Configuration::parse(&text, Path::new("KnapSaC.toml")).unwrap();
    let dependencies = configuration.package.unwrap().dependencies;
    assert_eq!(dependencies.len(), 5);

    let output = no_output();
    let git = Git::new(&output);
    let cache = open(&dir);
    for (dependency_name, dependency) in &dependencies {
        let (dir_of_package, package_name) = match dependency {
            Dependency::Git { url, reference } => {
                let revision = match reference {
                    // Choosing the version is not part of this test: the
                    // only tag is used.
                    GitReference::Version(_) => {
                        let tag = git.list_tags(url).unwrap().remove(0);
                        Revision::Tag {
                            tag: tag.name,
                            commit: tag.commit,
                        }
                    }
                    GitReference::Branch(branch) => {
                        Revision::Commit(git.branch_commit(url, branch).unwrap())
                    }
                    GitReference::Rev(commit) => Revision::Commit(commit.clone()),
                };
                let package =
                    found(cache.git_package(&git, url, &revision, dependency_name, &output));
                (source(&cache, &package), package.package.name)
            }
            Dependency::RelativePath(path) | Dependency::AbsolutePath(path) => {
                let package = path_package(&project, dependency_name, path).unwrap();
                (package.dir, package.package.name)
            }
            Dependency::Index { .. } => panic!("no dependency from the index"),
        };
        assert_eq!(&package_name, dependency_name);
        assert!(
            file_access::exists(&dir_of_package.join("KnapSaC.toml")).unwrap(),
            "{}",
            dir_of_package.display()
        );
    }
    let fft_source = source_entry(&cache, &fft, &fft_commit);
    assert!(file_access::exists(&fft_source.join("src/Fft.sac")).unwrap());
    assert!(file_access::exists(&source_entry(&cache, &plot, &plot_main)).unwrap());
    let blas_source = source_entry(&cache, &blas, &blas_commit);
    assert!(file_access::exists(&blas_source.join("libs/blas/KnapSaC.toml")).unwrap());
}

#[test]
fn a_package_in_the_root_and_in_a_listed_directory() {
    let dir = TestDir::new();
    let root = toml("numerics", "\n[packages]\nblas = \"libs/blas\"\n");
    let (remote, commit) = remote(
        &dir,
        "numerics",
        &[
            ("KnapSaC.toml", &root),
            ("libs/blas/KnapSaC.toml", &toml("blas", "")),
            ("libs/blas/src/Blas.sac", "module Blas;\n"),
        ],
        &[],
    );
    let cache = open(&dir);
    let revision = tag("v1.0.0", &commit);
    let numerics = found(lookup(&cache, &remote, &revision, "numerics"));
    assert_eq!(numerics.dir.as_str(), ".");
    assert_eq!(numerics.package.name, name("numerics"));
    assert_eq!(numerics.revision, revision);
    let blas = found(lookup(&cache, &remote, &revision, "blas"));
    assert_eq!(blas.dir.as_str(), "libs/blas");
    assert_eq!(blas.package.name, name("blas"));

    let entry = source_entry(&cache, &remote, &commit);
    assert_eq!(source(&cache, &numerics), entry);
    let blas_source = source(&cache, &blas);
    assert_eq!(blas_source, entry.join("libs").join("blas"));
    assert!(file_access::exists(&blas_source.join("src/Blas.sac")).unwrap());
}

#[test]
fn a_package_that_moved_between_two_versions() {
    let dir = TestDir::new();
    let (remote, old) = remote(
        &dir,
        "numerics",
        &[
            ("KnapSaC.toml", "[packages]\nfft = \"fft\"\n"),
            ("fft/KnapSaC.toml", &toml("fft", "")),
        ],
        &[],
    );
    let new = add_version(
        &dir,
        &remote,
        "fft-v2.0.0",
        &[
            ("KnapSaC.toml", "[packages]\nfft = \"libs/fft\"\n"),
            ("libs/fft/KnapSaC.toml", &toml("fft", "")),
        ],
        &[],
        &[],
    );
    let cache = open(&dir);
    let old_package = found(lookup(&cache, &remote, &tag("v1.0.0", &old), "fft"));
    let new_package = found(lookup(&cache, &remote, &tag("fft-v2.0.0", &new), "fft"));
    assert_eq!(old_package.dir.as_str(), "fft");
    assert_eq!(new_package.dir.as_str(), "libs/fft");
    assert_eq!(
        source(&cache, &old_package),
        source_entry(&cache, &remote, &old).join("fft")
    );
    assert_eq!(
        source(&cache, &new_package),
        source_entry(&cache, &remote, &new).join("libs").join("fft")
    );
}

#[test]
fn a_listed_directory_with_another_name_does_not_contain_the_package() {
    let dir = TestDir::new();
    let (remote, commit) = remote(
        &dir,
        "numerics",
        &[
            (
                "KnapSaC.toml",
                "[packages]\nblas = \"libs/blas\"\nfft = \"fft\"\n",
            ),
            ("libs/blas/KnapSaC.toml", &toml("lapack", "")),
            ("fft/KnapSaC.toml", "[packages]\n"),
        ],
        &[],
    );
    let cache = open(&dir);
    let revision = tag("v1.0.0", &commit);
    let reason = not_in_version(lookup(&cache, &remote, &revision, "blas"));
    match &reason {
        NotInVersion::OtherName {
            dir,
            name: listed,
            found,
        } => {
            assert_eq!(dir.as_str(), "libs/blas");
            assert_eq!(listed, &name("blas"));
            assert_eq!(found, &Some(name("lapack")));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        reason.to_string(),
        "the KnapSaC.toml in libs/blas is that of lapack, not blas"
    );
    let reason = not_in_version(lookup(&cache, &remote, &revision, "fft"));
    assert!(
        matches!(&reason, NotInVersion::OtherName { found: None, .. }),
        "{reason:?}"
    );
    // `lapack` is not listed, so its directory is not searched.
    let reason = not_in_version(lookup(&cache, &remote, &revision, "lapack"));
    assert!(
        matches!(&reason, NotInVersion::NotListed(listed) if *listed == name("lapack")),
        "{reason:?}"
    );
    assert_eq!(
        reason.to_string(),
        "the root KnapSaC.toml does not list lapack"
    );
}

#[test]
fn a_file_that_is_not_valid_skips_the_version() {
    let dir = TestDir::new();
    let (no_root, no_root_commit) = remote(&dir, "none", &[("README", "")], &[]);
    let (bad_root, bad_root_commit) = remote(&dir, "bad", &[("KnapSaC.toml", "[package\n")], &[]);
    let (remote, commit) = remote(
        &dir,
        "numerics",
        &[
            (
                "KnapSaC.toml",
                "[packages]\nblas = \"libs/blas\"\nfft = \"fft\"\nsolve = \"solve\"\n",
            ),
            ("libs/blas/KnapSaC.toml", "[package]\nname = \"blas\"\n"),
            (
                "solve/KnapSaC.toml",
                "[package]\nname = \"solve\"\nwrong = 1\n",
            ),
        ],
        &[],
    );
    let cache = open(&dir);

    let reason = not_in_version(lookup(&cache, &remote, &tag("v1.0.0", &commit), "blas"));
    assert!(
        matches!(&reason, NotInVersion::NotValid(dir, Invalid::Configuration(_)) if dir.as_str() == "libs/blas"),
        "{reason:?}"
    );
    assert!(
        reason
            .to_string()
            .starts_with("the KnapSaC.toml in libs/blas is not valid: "),
        "{reason}"
    );
    let reason = not_in_version(lookup(&cache, &remote, &tag("v1.0.0", &commit), "solve"));
    assert!(matches!(&reason, NotInVersion::NotValid(..)), "{reason:?}");
    let reason = not_in_version(lookup(&cache, &remote, &tag("v1.0.0", &commit), "fft"));
    assert!(
        matches!(&reason, NotInVersion::NoFile(dir) if dir.as_str() == "fft"),
        "{reason:?}"
    );
    assert_eq!(reason.to_string(), "fft has no KnapSaC.toml");
    let reason = not_in_version(lookup(
        &cache,
        &no_root,
        &tag("v1.0.0", &no_root_commit),
        "blas",
    ));
    assert!(matches!(reason, NotInVersion::NoRootFile), "{reason:?}");
    assert_eq!(reason.to_string(), "the root has no KnapSaC.toml");
    let reason = not_in_version(lookup(
        &cache,
        &bad_root,
        &tag("v1.0.0", &bad_root_commit),
        "blas",
    ));
    assert!(
        matches!(
            reason,
            NotInVersion::RootNotValid(Invalid::Configuration(_))
        ),
        "{reason:?}"
    );
}

#[test]
fn a_root_file_that_is_not_utf8_is_not_valid() {
    let dir = TestDir::new();
    let (remote, _) = remote(&dir, "numerics", &[("README", "")], &[]);
    // Writes a commit whose root file has the byte 0xFF, with `git
    // hash-object` and `git update-index`.
    let work_tree = dir.dir(".bytes");
    file_access::write(&work_tree.join("KnapSaC.toml"), [0xFF_u8, b'\n']).unwrap();
    let git = |arguments: &[&str]| {
        crate::git::run_git(
            crate::file_access::git::git_command()
                .arg("--git-dir")
                .arg(&remote)
                .arg("--work-tree")
                .arg(&work_tree)
                .args([
                    "-c",
                    "user.name=KnapSaC test",
                    "-c",
                    "user.email=test@knapsac.invalid",
                ])
                .args(arguments),
        )
        .unwrap()
    };
    git(&["add", "--all"]);
    git(&["commit", "--quiet", "--no-verify", "--message", "Bytes"]);
    file_access::remove_file(&remote.join("index")).unwrap();
    dir.tag(&remote, "v2.0.0", false);
    let commit = crate::git_test::rev_parse(&remote, "HEAD");
    let cache = open(&dir);
    let reason = not_in_version(lookup(&cache, &remote, &tag("v2.0.0", &commit), "numerics"));
    assert!(
        matches!(reason, NotInVersion::RootNotValid(Invalid::NotUtf8)),
        "{reason:?}"
    );
    assert_eq!(
        reason.to_string(),
        "the root KnapSaC.toml is not valid: it is not UTF-8"
    );
}

#[test]
fn a_file_that_cannot_be_read_is_an_error() {
    let dir = TestDir::new();
    let (remote, commit) = remote(
        &dir,
        "numerics",
        &[("KnapSaC.toml", &toml("numerics", ""))],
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
    match cache.git_package(
        &git,
        &url(&remote),
        &tag("v1.0.0", &commit),
        &name("numerics"),
        &output,
    ) {
        Err(CacheError::Git(GitError::Failed { command, .. })) => {
            assert!(command.contains(" cat-file -p "), "{command}");
        }
        other => panic!("{other:?}"),
    }
    assert_nothing_left(&cache, &remote, &commit);
}

#[test]
fn a_git_package_may_not_have_a_path_or_branch_dependency() {
    let dir = TestDir::new();
    let (remote, commit) = remote(
        &dir,
        "numerics",
        &[
            (
                "KnapSaC.toml",
                "[packages]\nfft = \"fft\"\nplot = \"plot\"\nsolve = \"solve\"\nblas = \"blas\"\n",
            ),
            (
                "fft/KnapSaC.toml",
                &toml(
                    "fft",
                    "\n[dependencies]\nutils = { relative-path = \"../utils\" }\n",
                ),
            ),
            (
                "plot/KnapSaC.toml",
                &toml(
                    "plot",
                    "\n[dependencies]\nfft = { git = \"/elsewhere/fft\", branch = \"main\" }\n",
                ),
            ),
            (
                "solve/KnapSaC.toml",
                &toml(
                    "solve",
                    &format!(
                        "\n[dependencies]\nblas = {{ git = \"/elsewhere/blas\", rev = \"{}\" }}\nutils = {{ absolute-path = \"/elsewhere/utils\" }}\n",
                        "a".repeat(40)
                    ),
                ),
            ),
            (
                "blas/KnapSaC.toml",
                &toml(
                    "blas",
                    "\n[dependencies]\nfft = \"1\"\nplot = { git = \"/elsewhere/plot\", version = \"0.3\" }\n",
                ),
            ),
        ],
        &[],
    );
    let cache = open(&dir);
    let revision = tag("v1.0.0", &commit);
    let short = &commit.as_str()[..8];
    match lookup(&cache, &remote, &revision, "fft") {
        Err(error @ CacheError::UnversionedDependency { .. }) => {
            assert_eq!(
                error.to_string(),
                format!(
                    "fft in {} at v1.0.0 ({short}) has a path dependency on utils; only the project and its path dependencies may have path dependencies",
                    remote.display()
                )
            );
        }
        other => panic!("{other:?}"),
    }
    let branch_revision = Revision::Commit(commit.clone());
    match lookup(&cache, &remote, &branch_revision, "plot") {
        Err(error @ CacheError::UnversionedDependency { .. }) => {
            assert_eq!(
                error.to_string(),
                format!(
                    "plot in {} at {commit} depends on fft on the branch main; only the project and its path dependencies may depend on a branch or a commit",
                    remote.display()
                )
            );
        }
        other => panic!("{other:?}"),
    }
    match lookup(&cache, &remote, &revision, "solve") {
        Err(CacheError::UnversionedDependency { dependency, .. }) => {
            assert!(
                matches!(*dependency, Unversioned::Rev(ref blas, _) if *blas == name("blas")),
                "{dependency:?}"
            );
        }
        other => panic!("{other:?}"),
    }
    // Versions from the index and from Git are allowed.
    found(lookup(&cache, &remote, &revision, "blas"));
}

/// A remote with a symbolic link at `libs` on the way to `libs/blas`, and
/// one with a submodule there. Returns them with their commits.
fn remotes_with_obstacles(dir: &TestDir) -> [(PathBuf, Commit, PartKind); 2] {
    let root = "[packages]\nblas = \"libs/blas\"\n";
    let (linked, linked_commit) = remote(
        dir,
        "linked",
        &[
            ("KnapSaC.toml", root),
            ("real/blas/KnapSaC.toml", &toml("blas", "")),
        ],
        &[("libs", "real")],
    );
    let (sub, sub_commit) =
        remote_with_submodules(dir, "sub", &[("KnapSaC.toml", root)], &[], &["libs"]);
    [
        (linked, linked_commit, PartKind::SymbolicLink),
        (sub, sub_commit, PartKind::Submodule),
    ]
}

/// Checks that `result` is the error for `libs` in `remote` at
/// `revision`, and that it names them.
fn assert_obstacle(
    result: Result<Lookup, CacheError>,
    remote: &Path,
    revision: &Revision,
    kind: PartKind,
) {
    match result {
        Err(
            ref error @ CacheError::NotAllowedOnTheWay {
                ref url,
                revision: ref found_revision,
                ref part,
                found,
            },
        ) => {
            assert_eq!(url, &remote.display().to_string());
            assert_eq!(found_revision, revision);
            assert_eq!(part.as_str(), "libs");
            assert_eq!(found, kind);
            let what = match kind {
                PartKind::SymbolicLink => "a symbolic link",
                _ => "a submodule",
            };
            assert_eq!(
                error.to_string(),
                format!(
                    "libs in {} at {revision} is {what}; KnapSaC does not allow them on the way to a KnapSaC.toml",
                    remote.display()
                )
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_obstacle_on_the_way_is_an_error_for_a_release_and_a_branch() {
    let dir = TestDir::new();
    let output = no_output();
    let git = Git::new(&output);
    let cache = open(&dir);
    for (remote, commit, kind) in remotes_with_obstacles(&dir) {
        let release = tag("v1.0.0", &commit);
        assert_obstacle(
            lookup(&cache, &remote, &release, "blas"),
            &remote,
            &release,
            kind,
        );
        assert_nothing_left(&cache, &remote, &commit);

        let branch = git
            .branch_commit(&url(&remote), &RefName::new("main").unwrap())
            .unwrap();
        assert_eq!(branch, commit);
        let on_branch = Revision::Commit(branch);
        assert_obstacle(
            lookup(&cache, &remote, &on_branch, "blas"),
            &remote,
            &on_branch,
            kind,
        );
        assert_nothing_left(&cache, &remote, &commit);
        assert!(
            format!("{on_branch}") == commit.as_str(),
            "a commit is named in full"
        );
    }
}

#[test]
fn an_obstacle_in_a_source_entry_is_an_error() {
    let dir = TestDir::new();
    let output = no_output();
    let git = Git::new(&output);
    let cache = open(&dir);
    for (remote, commit, kind) in remotes_with_obstacles(&dir) {
        cache
            .download_commit(&git, &url(&remote), &commit, &output)
            .unwrap();
        for revision in [tag("v1.0.0", &commit), Revision::Commit(commit.clone())] {
            assert_obstacle(
                lookup(&cache, &remote, &revision, "blas"),
                &remote,
                &revision,
                kind,
            );
            assert_nothing_left(&cache, &remote, &commit);
        }
    }
}

#[test]
fn the_source_records_its_use() {
    let dir = TestDir::new();
    let (remote, commit) = remote(
        &dir,
        "numerics",
        &[("KnapSaC.toml", &toml("numerics", ""))],
        &[],
    );
    let cache = open(&dir);
    let package = found(lookup(&cache, &remote, &tag("v1.0.0", &commit), "numerics"));
    let entry = Entry::source(&RepoKey::new(&url(&remote)), &commit);
    let used = cache.use_path(&entry, Use::Used);
    assert!(!file_access::exists(&used).unwrap());
    source(&cache, &package);
    set_old(&used);
    let before = file_access::metadata(&used).unwrap().modified().unwrap();

    // The second time, the entry exists, and the remote is not contacted.
    file_access::remove_dir_all(&remote).unwrap();
    let (program, log) = stand_in(&dir, "git", "git version 2.56.1");
    let output = no_output();
    let git = Git::new(&output).with_program(&program);
    let path = cache.git_source(&git, &package, &output).unwrap();
    assert_eq!(path, cache.entry_path(&entry));
    assert_eq!(calls(&log), Vec::<String>::new());
    let after = file_access::metadata(&used).unwrap().modified().unwrap();
    assert!(after > before, "{before:?} {after:?}");
}
