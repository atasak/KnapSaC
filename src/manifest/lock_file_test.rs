use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use proptest::prelude::*;
use semver::Version;

use crate::file_access;
use crate::manifest::configuration::{PackagePath, PathProblem};
use crate::manifest::git_url::{GitUrl, Refusal};
use crate::manifest::identifiers::{Commit, IdentifierError, PackageName, RefName};
use crate::manifest::lock_file::{
    FORMAT, LockFile, LockFileError, LockedPackage, PackageKind, Problem, Reference, Repository,
    Source, TEMPORARY_FILE_NAME,
};
use crate::testing::TestDir;

const PATH: &str = "/project/KnapSaC.lock";

fn parse(text: &str) -> Result<LockFile, LockFileError> {
    LockFile::parse(text, Path::new(PATH))
}

/// The line, package, field and problem of a file that breaks a rule.
fn invalid(text: &str) -> (usize, Option<String>, String, Problem) {
    match parse(text) {
        Err(LockFileError::Invalid {
            path,
            line,
            package,
            field,
            problem,
        }) => {
            assert_eq!(path, Path::new(PATH));
            (line, package, field, *problem)
        }
        other => panic!("expected an invalid field, got {other:?}"),
    }
}

fn name(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

const COMMIT: &str = "3147391d946bb4b6c68edd901f2add6ac1f31f8c";

/// The fields of a package `p` from Git with a version, as TOML.
const GIT_FIELDS: &[(&str, &str)] = &[
    ("source", "\"git\""),
    ("git", "\"https://gitlab.com/sac/p.git\""),
    ("dir", "\".\""),
    ("version", "\"0.3.2\""),
    ("tag", "\"p-v0.3.2\""),
    ("commit", "\"3147391d946bb4b6c68edd901f2add6ac1f31f8c\""),
    ("dependencies", "[]"),
];

/// A file with one `[[package]]` called `p`, on line 3, with `fields` from
/// line 5 on.
fn file_with(fields: &[(&str, &str)]) -> String {
    let mut text = String::from("version = 1\n\n[[package]]\nname = \"p\"\n");
    for (key, value) in fields {
        text.push_str(&format!("{key} = {value}\n"));
    }
    text
}

/// The project `root`, which depends on `p`, as the last entry of a file.
const ROOT: &str = "\n[[package]]\nname = \"root\"\ndependencies = [\"p\"]\n";

/// [`GIT_FIELDS`] with some fields changed, added at the end, or removed
/// (`None`), followed by the project [`ROOT`].
fn git_with(changes: &[(&str, Option<&str>)]) -> String {
    let mut fields: Vec<(&str, &str)> = GIT_FIELDS.to_vec();
    for (key, value) in changes {
        match (fields.iter().position(|(other, _)| other == key), value) {
            (Some(index), Some(value)) => fields[index].1 = value,
            (Some(index), None) => {
                fields.remove(index);
            }
            (None, Some(value)) => fields.push((key, value)),
            (None, None) => panic!("test setup: no field `{key}` to remove"),
        }
    }
    file_with(&fields) + ROOT
}

/// The line of a field of [`git_with`], whose fields start on line 5. A field
/// that is added comes after the others.
fn git_line(key: &str) -> usize {
    5 + GIT_FIELDS
        .iter()
        .position(|(other, _)| *other == key)
        .unwrap_or(GIT_FIELDS.len())
}

/// Checks that a file of [`git_with`] fails on `field` of `p`, on its line,
/// and gives the problem.
fn invalid_git_field(changes: &[(&str, Option<&str>)], field: &str) -> Problem {
    let (line, package, error_field, problem) = invalid(&git_with(changes));
    assert_eq!(
        (line, package.as_deref(), error_field.as_str()),
        (git_line(field), Some("p"), field)
    );
    problem
}

// The example of the design.

const EXAMPLE: &str = r#"# Written by KnapSaC. Do not edit.
version = 1

[[package]]
name = "blas"
source = "git"
git = "https://gitlab.com/sac/numerics.git"
dir = "libs/blas"
version = "1.4.1"
tag = "blas-v1.4.1"
commit = "3147391d946bb4b6c68edd901f2add6ac1f31f8c"
dependencies = []

[[package]]
name = "fft"
source = "index"
git = "https://gitlab.com/sac/fft.git"
dir = "."
version = "0.3.2"
tag = "v0.3.2"
commit = "a4e17c3b90d25f68e1b7c4a09d3f62e85b1c7a40"
dependencies = ["blas"]

[[package]]
name = "matrix"
dependencies = ["blas", "fft", "plot", "utils"]

[[package]]
name = "plot"
source = "git"
git = "https://github.com/someone/plot.git"
dir = "."
branch = "main"
commit = "5d2b8f1e9a7c3b6d4e2f0a8c6b4d2e0f8a6c4b2d"
dependencies = []

[[package]]
name = "utils"
relative-path = "../utils"
dependencies = []
"#;

#[test]
fn the_example_of_the_design_is_read_and_written_back_unchanged() {
    let lock_file = parse(EXAMPLE).unwrap();
    assert_eq!(lock_file.to_text(), EXAMPLE);

    let names: Vec<&str> = lock_file.packages.keys().map(PackageName::as_str).collect();
    assert_eq!(names, ["blas", "fft", "matrix", "plot", "utils"]);
    let blas = &lock_file.packages[&name("blas")];
    assert_eq!(
        blas.kind,
        PackageKind::Repository(Repository {
            source: Source::Git,
            git: GitUrl::new("https://gitlab.com/sac/numerics.git").unwrap(),
            dir: PackagePath::new("libs/blas").unwrap(),
            reference: Reference::Version {
                version: Version::new(1, 4, 1),
                tag: RefName::new("blas-v1.4.1").unwrap(),
            },
            commit: Commit::new(COMMIT).unwrap(),
        })
    );
    let fft = &lock_file.packages[&name("fft")];
    assert_eq!(fft.dependencies, BTreeSet::from([name("blas")]));
    let PackageKind::Repository(fft) = &fft.kind else {
        panic!("fft is from the index");
    };
    assert_eq!(fft.source, Source::Index);
    let matrix = &lock_file.packages[&name("matrix")];
    assert_eq!(matrix.kind, PackageKind::Project);
    assert_eq!(matrix.dependencies.len(), 4);
    let PackageKind::Repository(plot) = &lock_file.packages[&name("plot")].kind else {
        panic!("plot is from Git");
    };
    assert_eq!(
        plot.reference,
        Reference::Branch(RefName::new("main").unwrap())
    );
    assert_eq!(
        lock_file.packages[&name("utils")].kind,
        PackageKind::RelativePath("../utils".to_string())
    );
}

#[test]
fn a_package_with_a_rev_and_an_absolute_path_are_read_and_written_back() {
    let text = format!(
        "# Written by KnapSaC. Do not edit.\nversion = 1\n\n\
         [[package]]\nname = \"bench\"\ndependencies = [\"blas\", \"tools\"]\n\n\
         [[package]]\nname = \"blas\"\nsource = \"git\"\ngit = \"https://gitlab.com/sac/numerics.git\"\ndir = \"libs/blas\"\ncommit = \"{COMMIT}\"\ndependencies = []\n\n\
         [[package]]\nname = \"tools\"\nabsolute-path = \"/home/me/tools\"\ndependencies = []\n"
    );
    let lock_file = parse(&text).unwrap();
    let PackageKind::Repository(blas) = &lock_file.packages[&name("blas")].kind else {
        panic!("blas is from Git");
    };
    assert_eq!(blas.reference, Reference::Rev);
    assert_eq!(
        lock_file.packages[&name("tools")].kind,
        PackageKind::AbsolutePath("/home/me/tools".to_string())
    );
    assert_eq!(lock_file.to_text(), text);
}

#[test]
fn a_file_in_another_order_and_layout_is_written_sorted() {
    let text = "version = 1\n\
        [[package]]\ndependencies = [\"b\", \"a\"]\nname = \"c\"\n\
        [[package]]\nname = \"a\"\nabsolute-path = \"/a\"\ndependencies = []\n\
        [[package]]\nrelative-path = 'x\\y \"z\"'\nname = \"b\"\ndependencies = []\n";
    let written = parse(text).unwrap().to_text();
    assert_eq!(
        written,
        "# Written by KnapSaC. Do not edit.\nversion = 1\n\n\
         [[package]]\nname = \"a\"\nabsolute-path = \"/a\"\ndependencies = []\n\n\
         [[package]]\nname = \"b\"\nrelative-path = 'x\\y \"z\"'\ndependencies = []\n\n\
         [[package]]\nname = \"c\"\ndependencies = [\"a\", \"b\"]\n"
    );
    assert_eq!(parse(&written).unwrap(), parse(text).unwrap());
}

#[test]
fn a_path_with_special_characters_is_written_so_that_it_is_read_back() {
    for path in [
        "a\"b",
        "a\\b",
        "a'b\"c\\d",
        "line\nbreak",
        "tab\there",
        "\u{0}",
        "é/ü",
    ] {
        let mut lock_file = project("bench");
        lock_file.packages.insert(
            name("p"),
            LockedPackage {
                kind: PackageKind::RelativePath(path.to_string()),
                dependencies: BTreeSet::new(),
            },
        );
        assert_eq!(parse(&lock_file.to_text()).unwrap(), lock_file, "{path:?}");
    }
}

#[test]
fn a_file_without_a_project_is_an_error() {
    let (line, package, field, problem) = invalid("version = 1\n");
    assert_eq!(
        (line, package, field.as_str(), problem),
        (1, None, "package", Problem::NoProject)
    );
    let text = file_with(&[("relative-path", "\"../p\""), ("dependencies", "[]")]);
    let (line, package, field, problem) = invalid(&text);
    assert_eq!(
        (line, package, field.as_str(), problem),
        (3, None, "package", Problem::NoProject)
    );
}

#[test]
fn a_second_project_is_an_error() {
    let text = "version = 1\n\n[[package]]\nname = \"a\"\ndependencies = []\n\n\
                [[package]]\nname = \"b\"\ndependencies = []\n";
    let (line, package, field, problem) = invalid(text);
    assert_eq!(
        (line, package.as_deref(), field.as_str()),
        (7, Some("b"), "source")
    );
    assert_eq!(problem, Problem::SecondProject(name("a")));
}

#[test]
fn a_name_in_dependencies_without_a_package_is_an_error() {
    let text = format!(
        "{}\n[[package]]\nname = \"blas\"\nrelative-path = \"../blas\"\ndependencies = []\n",
        file_with(&[("dependencies", "[\"blas\",\n  \"ghost\"]")])
    );
    let (line, package, field, problem) = invalid(&text);
    assert_eq!(
        (line, package.as_deref(), field.as_str()),
        (6, Some("p"), "dependencies")
    );
    assert_eq!(problem, Problem::UnknownDependency(name("ghost")));
    assert_eq!(
        problem.to_string(),
        "there is no `[[package]]` called `ghost` in the file"
    );
}

// Files that cannot be read, and another format.

#[test]
fn another_format_is_an_error_that_says_that_another_version_wrote_it() {
    let error = parse("version = 2\n\n[[package]]\nnew-field = 1\n").unwrap_err();
    assert!(
        matches!(&error, LockFileError::Format { found: 2, .. }),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        format!(
            "`{PATH}` has format 2, so another version of KnapSaC wrote it; this version reads format {FORMAT}"
        )
    );
    assert!(error.details().is_empty());
}

#[test]
fn a_file_that_is_not_toml_cannot_be_read_and_suggests_removing_it() {
    let error = parse("version = 1\n\n[[package]\n").unwrap_err();
    assert!(
        matches!(&error, LockFileError::Syntax { line: 3, .. }),
        "{error:?}"
    );
    assert_eq!(
        error.details(),
        ["Remove `KnapSaC.lock` to choose every version again."]
    );
}

/// Before `toml_edit` 0.25.20, each invalid `{[] a = [1]}` lowered the limit on
/// nesting, so that the deep array after them overflowed the stack.
#[test]
fn deep_nesting_after_invalid_inline_tables_is_an_error() {
    let mut text: String = (0..10_000)
        .map(|index| format!("v{index} = {{[] a = [1]}}\n"))
        .collect();
    text.push_str(&format!(
        "x = {}{}\n",
        "[".repeat(10_000),
        "]".repeat(10_000)
    ));
    let error = parse(&text).unwrap_err();
    assert!(
        matches!(&error, LockFileError::Syntax { line: 1, .. }),
        "{error:?}"
    );
}

#[test]
fn a_field_that_fails_a_check_suggests_removing_the_file() {
    let error = parse(&git_with(&[("commit", Some("\"abc\""))])).unwrap_err();
    assert_eq!(
        error.to_string(),
        format!("`{PATH}`, line 10: invalid `commit` of package `p`")
    );
    assert_eq!(
        error.details(),
        ["Remove `KnapSaC.lock` to choose every version again."]
    );
    let wrapped = crate::Error::from(error);
    assert_eq!(
        wrapped.details(),
        ["Remove `KnapSaC.lock` to choose every version again."]
    );
}

#[test]
fn the_format_is_required_and_an_integer() {
    let (line, package, field, problem) = invalid("[[package]]\nname = \"p\"\ndependencies = []\n");
    assert_eq!(
        (line, package, field.as_str(), problem),
        (1, None, "version", Problem::Missing)
    );
    let (line, _, field, problem) = invalid("# A comment\nversion = \"1\"\n");
    assert_eq!(
        (line, field.as_str(), problem),
        (
            2,
            "version",
            Problem::WrongType {
                expected: "an integer",
                found: "a string"
            }
        )
    );
}

#[test]
fn an_unknown_field_at_the_top_is_an_error() {
    let (line, package, field, problem) = invalid("version = 1\nchecksum = \"x\"\n");
    assert_eq!(
        (line, package, field.as_str(), problem),
        (2, None, "checksum", Problem::Unknown)
    );
}

#[test]
fn package_must_be_a_list_of_tables() {
    let (line, _, field, problem) = invalid("version = 1\n\n[package]\nname = \"p\"\n");
    assert_eq!((line, field.as_str()), (3, "package"));
    assert_eq!(
        problem,
        Problem::WrongType {
            expected: "a list of tables, `[[package]]`",
            found: "a table"
        }
    );
}

// Each check when the file is read: the error names the package and the field.

#[test]
fn an_unknown_field_of_a_package_is_an_error() {
    let problem = invalid_git_field(&[("checksum", Some("\"x\""))], "checksum");
    assert_eq!(problem, Problem::Unknown);
}

#[test]
fn a_name_that_breaks_the_rules_is_an_error() {
    let text = "version = 1\n\n[[package]]\nname = \"Fft\"\ndependencies = []\n";
    let (line, package, field, problem) = invalid(text);
    assert_eq!(
        (line, package.as_deref(), field.as_str()),
        (4, Some("Fft"), "name")
    );
    assert_eq!(
        problem,
        Problem::Identifier(IdentifierError::Name("Fft".to_string()))
    );
    let text = "version = 1\n\n[[package]]\nname = \"exec\"\ndependencies = []\n";
    assert_eq!(invalid(text).3, Problem::Identifier(IdentifierError::Exec));
}

#[test]
fn a_name_in_dependencies_that_breaks_the_rules_is_an_error() {
    let text = file_with(&[("dependencies", "[\"blas\",\n  \"my fft\"]")]);
    let (line, package, field, problem) = invalid(&text);
    assert_eq!(
        (line, package.as_deref(), field.as_str()),
        (6, Some("p"), "dependencies")
    );
    assert_eq!(
        problem,
        Problem::Identifier(IdentifierError::Name("my fft".to_string()))
    );
}

#[test]
fn a_name_twice_in_dependencies_is_an_error() {
    let (_, _, field, problem) = invalid(&file_with(&[("dependencies", "[\"a\", \"a\"]")]));
    assert_eq!(field, "dependencies");
    assert_eq!(problem, Problem::DuplicateDependency(name("a")));
}

#[test]
fn two_packages_with_one_name_are_an_error() {
    let text = "version = 1\n\n[[package]]\nname = \"p\"\ndependencies = []\n\n\
                [[package]]\nname = \"p\"\nrelative-path = \"../p\"\ndependencies = []\n";
    let (line, package, field, problem) = invalid(text);
    assert_eq!(
        (line, package.as_deref(), field.as_str()),
        (8, Some("p"), "name")
    );
    assert_eq!(problem, Problem::DuplicatePackage(name("p")));
}

#[test]
fn name_and_dependencies_are_required() {
    let (line, package, field, problem) =
        invalid("version = 1\n\n[[package]]\ndependencies = []\n");
    assert_eq!(
        (line, package, field.as_str(), problem),
        (3, None, "name", Problem::Missing)
    );
    let (line, package, field, problem) = invalid(&file_with(&[]));
    assert_eq!(
        (line, package.as_deref(), field.as_str(), problem),
        (3, Some("p"), "dependencies", Problem::Missing)
    );
}

#[test]
fn a_git_that_is_refused_is_an_error() {
    let problem = invalid_git_field(&[("git", Some("\"ext::sh -c touch% /tmp/x\""))], "git");
    let Problem::GitUrl(error) = problem else {
        panic!("expected a refused URL, got {problem:?}");
    };
    assert_eq!(error.reason, Refusal::Transport("ext".to_string()));
    let problem = invalid_git_field(&[("git", Some("\"../p\""))], "git");
    assert!(
        matches!(&problem, Problem::GitUrl(error) if error.reason == Refusal::RelativePath),
        "{problem:?}"
    );
}

#[test]
fn a_commit_with_39_digits_or_a_capital_letter_is_an_error() {
    let short = &COMMIT[..39];
    let problem = invalid_git_field(&[("commit", Some(&format!("\"{short}\"")))], "commit");
    assert_eq!(
        problem,
        Problem::Identifier(IdentifierError::Commit(short.to_string()))
    );
    let capital = COMMIT.replacen('d', "D", 1);
    let problem = invalid_git_field(&[("commit", Some(&format!("\"{capital}\"")))], "commit");
    assert_eq!(problem, Problem::Uppercase(capital));
}

#[test]
fn a_commit_with_64_digits_is_valid() {
    let commit = "a".repeat(64);
    assert!(parse(&git_with(&[("commit", Some(&format!("\"{commit}\"")))])).is_ok());
}

#[test]
fn a_dir_with_dot_dot_a_leading_slash_or_an_empty_part_is_an_error() {
    for (dir, reason) in [
        ("libs/../blas", "it has a part `..`"),
        ("..", "it has a part `..`"),
        ("/libs/blas", "it starts with `/`"),
        ("libs//blas", "it has an empty part"),
        ("libs/blas/", "it ends with `/`"),
        ("libs/./blas", "it has a part `.`"),
        ("./libs", "it has a part `.`"),
        ("", "it is empty"),
    ] {
        let problem = invalid_git_field(&[("dir", Some(&format!("\"{dir}\"")))], "dir");
        assert_eq!(
            problem,
            Problem::Dir {
                dir: dir.to_string(),
                reason
            },
            "{dir}"
        );
    }
}

#[test]
fn a_tag_that_does_not_give_its_version_is_an_error() {
    for tag in [
        "p-v0.3.3",
        "q-v0.3.2",
        "v0.3.3",
        "p-0.3.2",
        "0.3.2",
        "p-v0.3.2+linux",
    ] {
        let problem = invalid_git_field(&[("tag", Some(&format!("\"{tag}\"")))], "tag");
        assert_eq!(
            problem,
            Problem::Tag {
                tag: RefName::new(tag).unwrap(),
                name: name("p"),
                version: Version::new(0, 3, 2),
            },
            "{tag}"
        );
    }
}

#[test]
fn a_tag_without_the_name_only_gives_a_version_of_the_package_in_the_root() {
    assert!(parse(&git_with(&[("tag", Some("\"v0.3.2\""))])).is_ok());
    let problem = invalid_git_field(
        &[("dir", Some("\"libs/p\"")), ("tag", Some("\"v0.3.2\""))],
        "tag",
    );
    assert!(matches!(problem, Problem::Tag { .. }), "{problem:?}");
}

#[test]
fn a_pre_release_version_and_its_tag_are_valid() {
    let lock_file = parse(&git_with(&[
        ("version", Some("\"1.3.0-beta.1\"")),
        ("tag", Some("\"p-v1.3.0-beta.1\"")),
    ]))
    .unwrap();
    let PackageKind::Repository(p) = &lock_file.packages[&name("p")].kind else {
        panic!("p is from Git");
    };
    assert!(
        matches!(&p.reference, Reference::Version { version, .. } if version.to_string() == "1.3.0-beta.1")
    );
}

#[test]
fn a_version_that_is_not_valid_or_has_build_metadata_is_an_error() {
    for version in ["1.2", "v1.2.3", "01.2.3", "1.2.3.4", ""] {
        let problem = invalid_git_field(&[("version", Some(&format!("\"{version}\"")))], "version");
        assert!(
            matches!(&problem, Problem::Version { text, .. } if text == version),
            "{version}: {problem:?}"
        );
    }
    let problem = invalid_git_field(&[("version", Some("\"0.3.2+linux\""))], "version");
    assert_eq!(problem, Problem::BuildMetadata("0.3.2+linux".to_string()));
}

#[test]
fn a_tag_and_a_branch_that_are_not_valid_ref_names_are_an_error() {
    for (value, reason) in [
        ("a..b", "it contains `..`"),
        (
            "x:y",
            "it contains a control character, a space, or one of `~`, `^`, `:`, `?`, `*`, `[` and `\\`",
        ),
    ] {
        let expected = Problem::Identifier(IdentifierError::RefName {
            name: value.to_string(),
            reason,
        });
        let problem = invalid_git_field(&[("tag", Some(&format!("\"{value}\"")))], "tag");
        assert_eq!(problem, expected, "tag {value}");
        let text = git_with(&[
            ("version", None),
            ("tag", None),
            ("branch", Some(&format!("\"{value}\""))),
        ]);
        let (line, package, field, problem) = invalid(&text);
        assert_eq!(
            (line, package.as_deref(), field.as_str(), problem),
            (10, Some("p"), "branch", expected),
            "branch {value}"
        );
    }
}

#[test]
fn a_source_other_than_index_and_git_is_an_error() {
    let problem = invalid_git_field(&[("source", Some("\"path\""))], "source");
    assert_eq!(problem, Problem::Source("path".to_string()));
}

#[test]
fn a_package_from_the_index_with_a_branch_is_an_error() {
    let text = git_with(&[
        ("source", Some("\"index\"")),
        ("version", None),
        ("tag", None),
        ("branch", Some("\"main\"")),
    ]);
    let (line, package, field, problem) = invalid(&text);
    assert_eq!(
        (line, package.as_deref(), field.as_str()),
        (10, Some("p"), "branch")
    );
    assert_eq!(
        problem,
        Problem::NotForKind {
            kind: "a package from the index"
        }
    );
}

#[test]
fn a_package_from_the_index_without_a_version_is_an_error() {
    let text = git_with(&[
        ("source", Some("\"index\"")),
        ("version", None),
        ("tag", None),
    ]);
    let (line, package, field, problem) = invalid(&text);
    assert_eq!(
        (line, package.as_deref(), field.as_str(), problem),
        (3, Some("p"), "version", Problem::IndexWithoutVersion)
    );
}

#[test]
fn a_version_without_a_tag_and_a_tag_without_a_version_are_an_error() {
    let (line, package, field, problem) = invalid(&git_with(&[("tag", None)]));
    assert_eq!(
        (line, package.as_deref(), field.as_str(), problem),
        (3, Some("p"), "tag", Problem::Missing)
    );
    let (_, _, field, problem) = invalid(&git_with(&[("version", None)]));
    assert_eq!((field.as_str(), problem), ("version", Problem::Missing));
}

#[test]
fn a_branch_with_a_version_is_an_error() {
    let problem = invalid_git_field(&[("branch", Some("\"main\""))], "branch");
    assert_eq!(problem, Problem::Conflict("version", "branch"));
}

#[test]
fn a_path_dependency_with_a_commit_is_an_error() {
    let text = file_with(&[
        ("relative-path", "\"../p\""),
        ("commit", &format!("\"{COMMIT}\"")),
        ("dependencies", "[]"),
    ]);
    let (line, package, field, problem) = invalid(&text);
    assert_eq!(
        (line, package.as_deref(), field.as_str()),
        (6, Some("p"), "commit")
    );
    assert_eq!(
        problem,
        Problem::NotForKind {
            kind: "a path dependency"
        }
    );
}

#[test]
fn a_package_from_git_with_a_path_is_an_error() {
    let problem = invalid_git_field(&[("relative-path", Some("\"../p\""))], "relative-path");
    assert_eq!(
        problem,
        Problem::NotForKind {
            kind: "a package from Git"
        }
    );
}

#[test]
fn the_project_with_a_git_is_an_error() {
    let text = file_with(&[
        ("git", "\"https://gitlab.com/sac/p.git\""),
        ("dependencies", "[]"),
    ]);
    let (line, package, field, problem) = invalid(&text);
    assert_eq!(
        (line, package.as_deref(), field.as_str()),
        (5, Some("p"), "git")
    );
    assert!(
        matches!(problem, Problem::NotForKind { kind } if kind.starts_with("the project")),
        "{problem:?}"
    );
}

#[test]
fn an_entry_without_dir_is_an_error() {
    let (line, package, field, problem) = invalid(&git_with(&[("dir", None)]));
    assert_eq!(
        (line, package.as_deref(), field.as_str(), problem),
        (3, Some("p"), "dir", Problem::Missing)
    );
    for key in ["git", "commit"] {
        let (_, _, field, problem) = invalid(&git_with(&[(key, None)]));
        assert_eq!((field.as_str(), problem), (key, Problem::Missing));
    }
}

#[test]
fn both_path_fields_are_an_error() {
    let text = file_with(&[
        ("relative-path", "\"../p\""),
        ("absolute-path", "\"/p\""),
        ("dependencies", "[]"),
    ]);
    let (line, _, field, problem) = invalid(&text);
    assert_eq!((line, field.as_str()), (6, "absolute-path"));
    assert_eq!(problem, Problem::Conflict("relative-path", "absolute-path"));
}

#[test]
fn paths_follow_the_rules_of_dependencies() {
    for (key, path, problem) in [
        ("relative-path", "", PathProblem::Empty),
        ("relative-path", "/p", PathProblem::Absolute),
        ("absolute-path", "", PathProblem::Empty),
        ("absolute-path", "../p", PathProblem::NotAbsolute),
    ] {
        let text = file_with(&[(key, &format!("\"{path}\"")), ("dependencies", "[]")]);
        let (line, _, field, error) = invalid(&text);
        assert_eq!((line, field.as_str()), (5, key));
        assert_eq!(
            error,
            Problem::Path {
                path: path.to_string(),
                problem
            }
        );
    }
}

#[test]
fn a_field_of_the_wrong_type_is_an_error() {
    let problem = invalid_git_field(&[("commit", Some("1"))], "commit");
    assert_eq!(
        problem,
        Problem::WrongType {
            expected: "a string",
            found: "an integer"
        }
    );
    let (_, _, field, problem) = invalid(&file_with(&[("dependencies", "\"blas\"")]));
    assert_eq!(field, "dependencies");
    assert_eq!(
        problem,
        Problem::WrongType {
            expected: "a list of strings",
            found: "a string"
        }
    );
}

// Reading and writing the file on disk.

/// A lock file with only the project `name`.
fn project(name_text: &str) -> LockFile {
    let mut lock_file = LockFile::default();
    lock_file.packages.insert(
        name(name_text),
        LockedPackage {
            kind: PackageKind::Project,
            dependencies: BTreeSet::new(),
        },
    );
    lock_file
}

#[test]
fn a_missing_file_reads_as_none() {
    let dir = TestDir::new();
    assert_eq!(LockFile::read(&dir.join("KnapSaC.lock")).unwrap(), None);
}

#[test]
fn a_file_that_is_written_is_read_back() {
    let dir = TestDir::new();
    let path = dir.join("KnapSaC.lock");
    let lock_file = parse(EXAMPLE).unwrap();
    lock_file.write(&path).unwrap();
    assert_eq!(file_access::read_to_string(&path).unwrap(), EXAMPLE);
    assert_eq!(LockFile::read(&path).unwrap(), Some(lock_file));
    assert!(!file_access::exists(&dir.join(TEMPORARY_FILE_NAME)).unwrap());
}

#[test]
fn an_interrupted_write_leaves_the_old_file() {
    let dir = TestDir::new();
    let path = dir.join("KnapSaC.lock");
    project("old").write(&path).unwrap();
    let temporary = project("new").write_temporary(&path).unwrap();
    assert_eq!(temporary, dir.join(TEMPORARY_FILE_NAME));
    assert_eq!(LockFile::read(&path).unwrap(), Some(project("old")));
}

#[test]
fn a_leftover_temporary_file_is_removed_and_the_file_is_written() {
    let dir = TestDir::new();
    let path = dir.join("KnapSaC.lock");
    project("old").write(&path).unwrap();
    dir.file(
        TEMPORARY_FILE_NAME,
        "version = 1\n\n[[package]]\nname = \"half",
    );
    project("new").write(&path).unwrap();
    assert_eq!(LockFile::read(&path).unwrap(), Some(project("new")));
    assert!(!file_access::exists(&dir.join(TEMPORARY_FILE_NAME)).unwrap());
}

#[test]
fn a_leftover_symbolic_link_is_removed_and_not_followed() {
    let dir = TestDir::new();
    let path = dir.join("KnapSaC.lock");
    let other = dir.file("other", "not KnapSaC's\n");
    let link = dir.join(TEMPORARY_FILE_NAME);
    file_access::check_path(&link).unwrap();
    std::os::unix::fs::symlink("other", &link).unwrap();
    project("new").write(&path).unwrap();
    assert_eq!(
        file_access::read_to_string(&other).unwrap(),
        "not KnapSaC's\n"
    );
    assert_eq!(LockFile::read(&path).unwrap(), Some(project("new")));
    assert!(file_access::symlink_metadata(&path).unwrap().is_file());
}

#[test]
fn a_file_that_cannot_be_read_on_disk_names_the_file() {
    let dir = TestDir::new();
    let path = dir.file("KnapSaC.lock", "version = 1\n\n[[package]]\nname = \"p\"\n");
    let error = LockFile::read(&path).unwrap_err();
    assert!(
        matches!(&error, LockFileError::Invalid { path: error_path, field, .. } if *error_path == path && field == "dependencies"),
        "{error:?}"
    );
}

// Property tests.

fn package_name() -> impl Strategy<Value = PackageName> {
    "[a-z][a-z0-9_-]{0,6}".prop_filter_map("a valid name", |name| PackageName::new(&name).ok())
}

fn version() -> impl Strategy<Value = Version> {
    (
        0u64..30,
        0u64..30,
        0u64..30,
        proptest::option::of("(alpha|beta|rc|x-y|[0-9]{1,3})(\\.(alpha|[0-9]{1,3}))?"),
    )
        .prop_filter_map("a valid version", |(major, minor, patch, pre)| {
            let text = match pre {
                Some(pre) => format!("{major}.{minor}.{patch}-{pre}"),
                None => format!("{major}.{minor}.{patch}"),
            };
            Version::parse(&text).ok()
        })
}

fn dir() -> impl Strategy<Value = PackagePath> {
    prop_oneof![
        Just(".".to_string()),
        "[a-z0-9._-]{1,5}(/[a-z0-9._-]{1,5}){0,3}",
    ]
    .prop_filter_map("a valid dir", |text| {
        PackagePath::new(&text)
            .ok()
            .filter(|path| path.as_str() == text)
    })
}

fn git_url() -> impl Strategy<Value = GitUrl> {
    proptest::sample::select(vec![
        "https://gitlab.com/sac/numerics.git",
        "git@github.com:sac/fft.git",
        "ssh://git@example.com:2222/a b.git",
        "/home/me/fft",
        "file:///srv/\"quoted\"\\path",
    ])
    .prop_map(|url| GitUrl::new(url).unwrap())
}

fn commit() -> impl Strategy<Value = Commit> {
    "[0-9a-f]{40}|[0-9a-f]{64}".prop_map(|commit| Commit::new(&commit).unwrap())
}

fn branch() -> impl Strategy<Value = RefName> {
    "[a-z][a-zA-Z0-9/._@-]{0,10}"
        .prop_filter_map("a valid ref name", |name| RefName::new(&name).ok())
}

/// The choices for one package other than the project, which
/// [`locked_package`] turns into a package for its name.
#[derive(Debug, Clone)]
enum Choice {
    Repository {
        from_index: bool,
        git: GitUrl,
        dir: PackagePath,
        reference: ReferenceChoice,
        commit: Commit,
    },
    RelativePath(String),
    AbsolutePath(String),
}

#[derive(Debug, Clone)]
enum ReferenceChoice {
    Version { version: Version, short_tag: bool },
    Branch(RefName),
    Rev,
}

fn choice() -> impl Strategy<Value = Choice> {
    let reference = prop_oneof![
        (version(), any::<bool>())
            .prop_map(|(version, short_tag)| ReferenceChoice::Version { version, short_tag }),
        branch().prop_map(ReferenceChoice::Branch),
        Just(ReferenceChoice::Rev),
    ];
    prop_oneof![
        (any::<bool>(), git_url(), dir(), reference, commit()).prop_map(
            |(from_index, git, dir, reference, commit)| Choice::Repository {
                from_index,
                git,
                dir,
                reference,
                commit,
            }
        ),
        "[^/](.|\n){0,10}".prop_map(Choice::RelativePath),
        "(.|\n){0,10}".prop_map(|path| Choice::AbsolutePath(format!("/{path}"))),
    ]
}

/// The package `name` for a choice, made valid: a package from the index has
/// a version, and its tag gives that version.
fn locked_package(
    name: &PackageName,
    choice: Choice,
    dependencies: BTreeSet<PackageName>,
) -> LockedPackage {
    let kind = match choice {
        Choice::RelativePath(path) => PackageKind::RelativePath(path),
        Choice::AbsolutePath(path) => PackageKind::AbsolutePath(path),
        Choice::Repository {
            from_index,
            git,
            dir,
            reference,
            commit,
        } => {
            let reference = match reference {
                ReferenceChoice::Version { version, short_tag } => {
                    let tag = if short_tag && dir.is_package_dir() {
                        format!("v{version}")
                    } else {
                        format!("{name}-v{version}")
                    };
                    Reference::Version {
                        version,
                        tag: RefName::new(&tag).unwrap(),
                    }
                }
                ReferenceChoice::Branch(branch) => Reference::Branch(branch),
                ReferenceChoice::Rev => Reference::Rev,
            };
            let source = match (&reference, from_index) {
                (Reference::Version { .. }, true) => Source::Index,
                _ => Source::Git,
            };
            PackageKind::Repository(Repository {
                source,
                git,
                dir,
                reference,
                commit,
            })
        }
    };
    LockedPackage { kind, dependencies }
}

/// A valid lock file: one of its packages is the project, and each name in
/// `dependencies` is one of its packages.
fn lock_file() -> impl Strategy<Value = LockFile> {
    (
        proptest::collection::btree_map(
            package_name(),
            (
                choice(),
                proptest::collection::vec(any::<prop::sample::Index>(), 0..4),
            ),
            1..6,
        ),
        any::<prop::sample::Index>(),
    )
        .prop_map(|(packages, project)| {
            let names: Vec<PackageName> = packages.keys().cloned().collect();
            let project = project.get(&names).clone();
            LockFile {
                packages: packages
                    .into_iter()
                    .map(|(name, (choice, indices))| {
                        let dependencies: BTreeSet<PackageName> = indices
                            .iter()
                            .map(|index| index.get(&names).clone())
                            .collect();
                        let package = if name == project {
                            LockedPackage {
                                kind: PackageKind::Project,
                                dependencies,
                            }
                        } else {
                            locked_package(&name, choice, dependencies)
                        };
                        (name, package)
                    })
                    .collect::<BTreeMap<_, _>>(),
            }
        })
}

/// `text` with its packages in the order of `keys`, and the names in each
/// `dependencies` reversed.
fn reordered(text: &str, keys: &[u32]) -> String {
    let mut blocks: Vec<&str> = text.split("\n[[package]]\n").collect();
    let header = blocks.remove(0);
    let mut keyed: Vec<(u32, &str)> = keys.iter().copied().zip(blocks).collect();
    keyed.sort_by_key(|(key, _)| *key);
    let mut result = header.to_string();
    for (_, block) in keyed {
        result.push_str("\n[[package]]\n");
        for line in block.lines() {
            match line
                .strip_prefix("dependencies = [")
                .and_then(|rest| rest.strip_suffix(']'))
            {
                Some(names) if !names.is_empty() => {
                    let mut names: Vec<&str> = names.split(", ").collect();
                    names.reverse();
                    result.push_str(&format!("dependencies = [{}]\n", names.join(", ")));
                }
                _ => {
                    result.push_str(line);
                    result.push('\n');
                }
            }
        }
    }
    result
}

#[test]
fn reordered_moves_packages_and_reverses_dependencies() {
    let text = "version = 1\n\n[[package]]\nname = \"a\"\ndependencies = [\"x\", \"y\"]\n\n[[package]]\nname = \"b\"\ndependencies = []\n";
    assert_eq!(
        reordered(text, &[2, 1]),
        "version = 1\n\n[[package]]\nname = \"b\"\ndependencies = []\n\n[[package]]\nname = \"a\"\ndependencies = [\"y\", \"x\"]\n"
    );
}

proptest! {
    #![proptest_config(crate::testing::proptest_config::config())]

    #[test]
    fn writing_and_reading_any_lock_file_changes_nothing(lock_file in lock_file()) {
        let text = lock_file.to_text();
        let read = parse(&text);
        prop_assert!(read.is_ok(), "{text}\n{read:?}");
        let read = read.unwrap();
        prop_assert_eq!(&read, &lock_file);
        prop_assert_eq!(read.to_text(), text);
    }

    #[test]
    fn the_same_packages_in_another_order_give_the_same_file(
        lock_file in lock_file(),
        keys in proptest::collection::vec(any::<u32>(), 6),
    ) {
        let text = lock_file.to_text();
        let other = reordered(&text, &keys);
        let read = parse(&other);
        prop_assert!(read.is_ok(), "{other}\n{read:?}");
        prop_assert_eq!(read.unwrap().to_text(), text);
    }

    #[test]
    fn reading_any_text_never_panics(text in "(.|\n){0,200}") {
        let _ = parse(&text);
    }
}
