use std::path::{Path, PathBuf};

use proptest::prelude::*;

use crate::file_access::FileAccessError;
use crate::manifest::configuration::{
    Configuration, ConfigurationError, Dependency, GitReference, PackagePath, PathProblem, Problem,
};
use crate::manifest::git_url::Refusal;
use crate::manifest::identifiers::{Commit, IdentifierError, PackageName, ProfileName, RefName};
use crate::testing::TestDir;

const PATH: &str = "/project/KnapSaC.toml";

fn parse(text: &str) -> Result<Configuration, ConfigurationError> {
    Configuration::parse(text, Path::new(PATH))
}

/// A valid version requirement.
fn req(text: &str) -> semver::VersionReq {
    semver::VersionReq::parse(text).unwrap()
}

/// The package of a file that must be valid.
fn package(text: &str) -> crate::manifest::configuration::Package {
    parse(text)
        .unwrap_or_else(|error| panic!("{error}: {error:?}"))
        .package
        .expect("the file has `[package]`")
}

/// The line, field and problem of a file that breaks a rule.
fn invalid(text: &str) -> (usize, String, Problem) {
    match parse(text) {
        Err(ConfigurationError::Invalid {
            path,
            line,
            field,
            problem,
        }) => {
            assert_eq!(path, Path::new(PATH));
            (line, field, problem)
        }
        other => panic!("expected an invalid field, got {other:?}"),
    }
}

fn name(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

/// A package with one executable, followed by `rest`.
fn with_executable(rest: &str) -> String {
    format!(
        "[package]\nname = \"p\"\n\n[[executable]]\nname = \"p\"\nmain = \"main.sac\"\n\n{rest}"
    )
}

/// The dependency `d` of a file with only that dependency.
fn dependency(value: &str) -> Dependency {
    let mut package = package(&with_executable(&format!("[dependencies]\nd = {value}\n")));
    package.dependencies.remove(&name("d")).unwrap()
}

/// The problem of a dependency `d` that breaks a rule, after checking that
/// it is on its line and names `field`.
fn invalid_dependency(value: &str, field: &str) -> Problem {
    let (line, error_field, problem) =
        invalid(&with_executable(&format!("[dependencies]\nd = {value}\n")));
    assert_eq!((line, error_field.as_str()), (9, field));
    problem
}

fn path_problem(path: &str, problem: PathProblem) -> Problem {
    Problem::Path {
        path: path.to_string(),
        problem,
    }
}

const COMMIT: &str = "3147391d946bb4b6c68edd901f2add6ac1f31f8c";

// The examples of the design.

#[test]
fn the_example_of_the_design_is_read() {
    let configuration = parse(
        r#"[package]
name = "matrix"

[library]
dirs = ["src/linalg", "src/solvers"]

[[executable]]
name = "bench"
main = "src/bench.sac"

[dependencies]
fft = "0.3"
blas = { git = "https://gitlab.com/sac/numerics.git", version = "1.2" }
utils = { relative-path = "../utils" }
"#,
    )
    .unwrap();
    assert!(configuration.packages.is_empty());
    let package = configuration.package.unwrap();
    assert_eq!(package.name, name("matrix"));
    let library = package.library.clone().unwrap();
    let dirs: Vec<&str> = library.dirs.iter().map(PackagePath::as_str).collect();
    assert_eq!(dirs, ["src/linalg", "src/solvers"]);
    assert_eq!(package.executables.len(), 1);
    assert_eq!(package.executables[0].name.as_str(), "bench");
    assert_eq!(package.executables[0].main.as_str(), "src/bench.sac");
    assert_eq!(package.executables[0].profile, None);
    assert!(package.profiles.is_empty());
    assert_eq!(
        package.dependencies[&name("fft")],
        Dependency::Index {
            version: req("0.3")
        }
    );
    match &package.dependencies[&name("blas")] {
        Dependency::Git { url, reference } => {
            assert_eq!(url.as_str(), "https://gitlab.com/sac/numerics.git");
            assert_eq!(*reference, GitReference::Version(req("1.2")));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        package.dependencies[&name("utils")],
        Dependency::RelativePath(PathBuf::from("../utils"))
    );
}

#[test]
fn the_root_file_of_a_repository_lists_its_packages() {
    let configuration = parse(
        r#"# KnapSaC.toml in the root of https://gitlab.com/sac/numerics.git
[package]            # optional: a package in the root itself
name = "numerics"
# …
[library]
dirs = "src"

[packages]           # the other packages in this repository
fft2d = "fft2d"
blas = "libs/blas"
"#,
    )
    .unwrap();
    assert_eq!(configuration.package.unwrap().name, name("numerics"));
    let packages: Vec<(&str, &str)> = configuration
        .packages
        .iter()
        .map(|(name, dir)| (name.as_str(), dir.as_str()))
        .collect();
    assert_eq!(packages, [("blas", "libs/blas"), ("fft2d", "fft2d")]);
}

#[test]
fn a_root_file_may_have_only_packages() {
    let configuration = parse("[packages]\nfft2d = \"fft2d\"\nblas = \"libs/blas\"\n").unwrap();
    assert_eq!(configuration.package, None);
    assert_eq!(configuration.packages.len(), 2);
}

#[test]
fn an_empty_file_describes_no_package() {
    let configuration = parse("").unwrap();
    assert_eq!(configuration.package, None);
    assert!(configuration.packages.is_empty());
}

#[test]
fn dirs_is_a_string_or_a_list() {
    let library = package("[package]\nname = \"p\"\n[library]\ndirs = \"src\"\n")
        .library
        .unwrap();
    assert_eq!(library.dirs, [PackagePath::new("src").unwrap()]);
    let library = package(
        "[package]\nname = \"p\"\n[library]\ndirs = [\"src/linalg\", \"src/solvers\", \"contrib/Blas.sac\"]\n",
    )
    .library
    .unwrap();
    let dirs: Vec<&str> = library.dirs.iter().map(PackagePath::as_str).collect();
    assert_eq!(dirs, ["src/linalg", "src/solvers", "contrib/Blas.sac"]);
}

#[test]
fn an_executable_has_a_profile_of_the_same_file() {
    let package = package(
        r#"[package]
name = "p"

[[executable]]
name = "bench"
main = "src/bench.sac"
profile = "release"

[profile.release]
sac2c = ["-O3", "-maxoptcyc", "20"]

[profile.checks]
sac2c = ["-check", "c", "-cppI", "include"]
"#,
    );
    let release = ProfileName::new("release").unwrap();
    assert_eq!(package.executables[0].profile, Some(release.clone()));
    assert_eq!(
        package.profiles[&release].sac2c,
        ["-O3", "-maxoptcyc", "20"]
    );
    assert_eq!(
        package.profiles[&ProfileName::new("checks").unwrap()].sac2c,
        ["-check", "c", "-cppI", "include"]
    );
}

#[test]
fn the_dependencies_of_the_design_are_read() {
    let index = Dependency::Index {
        version: req("0.3"),
    };
    assert_eq!(dependency("\"0.3\""), index);
    assert_eq!(dependency("{ version = \"0.3\" }"), index);
    match dependency("{ git = \"https://gitlab.com/x/fft.git\", version = \"0.3\" }") {
        Dependency::Git { url, reference } => {
            assert_eq!(url.as_str(), "https://gitlab.com/x/fft.git");
            assert_eq!(reference, GitReference::Version(req("0.3")));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        dependency("{ relative-path = \"../utils\" }"),
        Dependency::RelativePath(PathBuf::from("../utils"))
    );
    assert_eq!(
        dependency("{ absolute-path = \"/home/me/utils\" }"),
        Dependency::AbsolutePath(PathBuf::from("/home/me/utils"))
    );
    match dependency("{ git = \"https://gitlab.com/sac/fft.git\", branch = \"main\" }") {
        Dependency::Git { reference, .. } => {
            assert_eq!(
                reference,
                GitReference::Branch(RefName::new("main").unwrap())
            );
        }
        other => panic!("{other:?}"),
    }
    match dependency(&format!(
        "{{ git = \"https://gitlab.com/sac/numerics.git\", rev = \"{COMMIT}\" }}"
    )) {
        Dependency::Git { reference, .. } => {
            assert_eq!(reference, GitReference::Rev(Commit::new(COMMIT).unwrap()));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_rev_with_capital_letters_is_the_same_commit_in_lowercase() {
    let upper = COMMIT.to_ascii_uppercase();
    match dependency(&format!("{{ git = \"/srv/fft\", rev = \"{upper}\" }}")) {
        Dependency::Git {
            reference: GitReference::Rev(commit),
            ..
        } => assert_eq!(commit.as_str(), COMMIT),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_dependency_can_be_a_table_of_its_own() {
    let package = package(&with_executable(
        "[dependencies.fft]\ngit = \"/srv/fft\"\nversion = \"0.3\"\n",
    ));
    assert!(matches!(
        &package.dependencies[&name("fft")],
        Dependency::Git { reference: GitReference::Version(version), .. } if *version == req("0.3")
    ));
}

#[test]
fn the_files_of_knapsac_init_are_read() {
    let package_ = package(
        "[package]\nname = \"matrix\"\n\n[[executable]]\nname = \"matrix\"\nmain = \"src/main.sac\"\n\n[dependencies]\n",
    );
    assert_eq!(package_.executables[0].main.as_str(), "src/main.sac");
    assert!(package_.dependencies.is_empty());
    let package_ =
        package("[package]\nname = \"my-matrix\"\n\n[library]\ndirs = \"src\"\n\n[dependencies]\n");
    assert_eq!(
        package_.library.unwrap().dirs,
        [PackagePath::new("src").unwrap()]
    );
}

#[test]
fn other_forms_of_the_same_toml_are_read() {
    let package = package(
        "package = { name = \"p\" }\nexecutable = [{ name = \"a\", main = \"a.sac\" }, { name = \"b\", main = \"b.sac\" }]\nprofile.fast.sac2c = [\"-O3\"]\ndependencies.fft.version = \"1\"\n",
    );
    assert_eq!(package.name, name("p"));
    assert_eq!(package.executables.len(), 2);
    assert_eq!(package.executables[1].main.as_str(), "b.sac");
    assert_eq!(package.profiles.len(), 1);
    assert_eq!(
        package.dependencies[&name("fft")],
        Dependency::Index { version: req("1") }
    );
}

#[test]
fn an_executable_may_be_called_exec() {
    let package =
        package("[package]\nname = \"p\"\n[[executable]]\nname = \"exec\"\nmain = \"main.sac\"\n");
    assert_eq!(package.executables[0].name.as_str(), "exec");
}

#[test]
fn paths_in_the_package_are_normalized() {
    let library = package("[package]\nname = \"p\"\n[library]\ndirs = [\"./src/\", \"lib//a\"]\n")
        .library
        .unwrap();
    let dirs: Vec<&str> = library.dirs.iter().map(PackagePath::as_str).collect();
    assert_eq!(dirs, ["src", "lib/a"]);
    let library = package("[package]\nname = \"p\"\n[library]\ndirs = \"./\"\n")
        .library
        .unwrap();
    assert!(library.dirs[0].is_package_dir());
}

// Errors of the file as a whole.

#[test]
fn a_file_that_cannot_be_read_is_an_error() {
    let dir = TestDir::new();
    let error = Configuration::read(&dir.join("KnapSaC.toml")).unwrap_err();
    assert!(
        matches!(
            &error,
            ConfigurationError::FileAccess(FileAccessError::Io {
                operation: "read",
                ..
            })
        ),
        "{error:?}"
    );
}

#[test]
fn a_file_is_read_from_disk() {
    let dir = TestDir::new();
    let path = dir.file(
        "KnapSaC.toml",
        "[package]\nname = \"p\"\n[library]\ndirs = \"src\"\n",
    );
    let configuration = Configuration::read(&path).unwrap();
    assert_eq!(configuration.package.unwrap().name, name("p"));
    let path = dir.file("Other.toml", "[package]\nnam = \"p\"\n");
    match Configuration::read(&path).unwrap_err() {
        ConfigurationError::Invalid {
            path: error_path, ..
        } => assert_eq!(error_path, path),
        other => panic!("{other:?}"),
    }
}

#[test]
fn invalid_toml_is_an_error_with_its_line() {
    match parse("[package]\nname = \"p\"\nname = \"q\"\n").unwrap_err() {
        ConfigurationError::Syntax {
            path,
            line,
            message,
        } => {
            assert_eq!(path, Path::new(PATH));
            assert_eq!(line, 3);
            assert_eq!(message, "duplicate key");
        }
        other => panic!("{other:?}"),
    }
    match parse("[package]\nname = p\n").unwrap_err() {
        ConfigurationError::Syntax { line, .. } => assert_eq!(line, 2),
        other => panic!("{other:?}"),
    }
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
    match parse(&text).unwrap_err() {
        ConfigurationError::Syntax { line, .. } => assert_eq!(line, 1),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_unknown_table_is_an_error() {
    let (line, field, problem) = invalid(&with_executable("[dependecies]\nfft = \"0.3\"\n"));
    assert_eq!(
        (line, field.as_str(), problem),
        (8, "dependecies", Problem::Unknown)
    );
}

#[test]
fn unknown_fields_are_errors() {
    let cases = [
        (
            "[package]\nname = \"p\"\nversion = \"1.2.0\"\n",
            3,
            "package.version",
        ),
        (
            "[package]\nname = \"p\"\n[library]\ndirs = \"src\"\nmodules = []\n",
            5,
            "library.modules",
        ),
        (
            "[package]\nname = \"p\"\n[[executable]]\nname = \"a\"\nmain = \"a.sac\"\nargs = []\n",
            6,
            "executable.args",
        ),
        (
            &with_executable("[profile.fast]\nsac2c = []\ncc = []\n"),
            10,
            "profile.fast.cc",
        ),
        (
            &with_executable("[dependencies]\nfft = { version = \"1\", path = \"x\" }\n"),
            9,
            "dependencies.fft.path",
        ),
        ("[packages]\n[workspace]\n", 2, "workspace"),
    ];
    for (text, expected_line, expected_field) in cases {
        let (line, field, problem) = invalid(text);
        assert_eq!(
            (line, field.as_str(), problem),
            (expected_line, expected_field, Problem::Unknown),
            "{text}"
        );
    }
}

#[test]
fn missing_fields_are_errors() {
    let cases = [
        ("[package]\n[library]\ndirs = \"src\"\n", 1, "package.name"),
        ("[package]\nname = \"p\"\n\n[library]\n", 4, "library.dirs"),
        (
            "[package]\nname = \"p\"\n[[executable]]\nmain = \"a.sac\"\n",
            3,
            "executable.name",
        ),
        (
            "[package]\nname = \"p\"\n[[executable]]\nname = \"a\"\n",
            3,
            "executable.main",
        ),
        (
            &with_executable("[profile.fast]\n"),
            8,
            "profile.fast.sac2c",
        ),
        (
            &with_executable("[dependencies]\nfft = {}\n"),
            9,
            "dependencies.fft.version",
        ),
    ];
    for (text, expected_line, expected_field) in cases {
        let (line, field, problem) = invalid(text);
        assert_eq!(
            (line, field.as_str(), problem),
            (expected_line, expected_field, Problem::Missing),
            "{text}"
        );
    }
}

#[test]
fn values_of_the_wrong_type_are_errors() {
    let wrong = |expected, found| Problem::WrongType { expected, found };
    let cases = [
        (
            "package = \"p\"\n",
            1,
            "package",
            wrong("a table", "a string"),
        ),
        (
            "[package]\nname = 5\n",
            2,
            "package.name",
            wrong("a string", "an integer"),
        ),
        (
            "[package]\nname = \"p\"\n[library]\ndirs = 1.5\n",
            4,
            "library.dirs",
            wrong("a string or a list of strings", "a float"),
        ),
        (
            "[package]\nname = \"p\"\n[library]\ndirs = [\"src\", true]\n",
            4,
            "library.dirs",
            wrong("a string", "a boolean"),
        ),
        (
            "[package]\nname = \"p\"\n[executable]\nname = \"a\"\nmain = \"a.sac\"\n",
            3,
            "executable",
            wrong("a list of tables, `[[executable]]`", "a table"),
        ),
        (
            "executable = [\"a\"]\n[package]\nname = \"p\"\n",
            1,
            "executable",
            wrong("a table", "a string"),
        ),
        (
            &with_executable("[profile.fast]\nsac2c = \"-O3\"\n"),
            9,
            "profile.fast.sac2c",
            wrong("a list of strings", "a string"),
        ),
        (
            &with_executable("[dependencies]\nfft = 3\n"),
            9,
            "dependencies.fft",
            wrong("a version requirement or a table", "an integer"),
        ),
        (
            &with_executable("[dependencies]\nfft = { git = [\"/srv/fft\"], version = \"1\" }\n"),
            9,
            "dependencies.fft.git",
            wrong("a string", "a list"),
        ),
        (
            "packages = 1\n",
            1,
            "packages",
            wrong("a table", "an integer"),
        ),
    ];
    for (text, expected_line, expected_field, expected) in cases {
        let (line, field, problem) = invalid(text);
        assert_eq!(
            (line, field.as_str(), problem),
            (expected_line, expected_field, expected),
            "{text}"
        );
    }
}

#[test]
fn a_package_without_a_library_or_an_executable_is_an_error() {
    let (line, field, problem) =
        invalid("# A package\n[package]\nname = \"p\"\n\n[dependencies]\n");
    assert_eq!(
        (line, field.as_str(), problem),
        (2, "package", Problem::Empty)
    );
}

#[test]
fn tables_of_a_package_without_package_are_errors() {
    for (text, expected_field) in [
        ("[library]\ndirs = \"src\"\n", "library"),
        ("[packages]\n[dependencies]\n", "dependencies"),
        (
            "[[executable]]\nname = \"a\"\nmain = \"a.sac\"\n",
            "executable",
        ),
        ("[profile.fast]\nsac2c = []\n", "profile"),
    ] {
        let (_, field, problem) = invalid(text);
        assert_eq!(
            (field.as_str(), problem),
            (expected_field, Problem::WithoutPackage),
            "{text}"
        );
    }
}

// Names.

#[test]
fn names_that_break_the_rules_are_errors() {
    for bad in ["Matrix", "1matrix", "-m", "ma.trix", "", &"m".repeat(65)] {
        let (_, field, problem) = invalid(&format!("[package]\nname = \"{bad}\"\n"));
        assert_eq!(field, "package.name");
        assert_eq!(
            problem,
            Problem::Identifier(IdentifierError::Name(bad.to_string()))
        );
    }
    let longest = "m".repeat(64);
    let package = package(&format!(
        "[package]\nname = \"{longest}\"\n[library]\ndirs = \"src\"\n"
    ));
    assert_eq!(package.name.as_str(), longest);
}

#[test]
fn a_package_called_exec_is_an_error() {
    let (line, field, problem) = invalid("[package]\nname = \"exec\"\n");
    assert_eq!(
        (line, field.as_str(), problem),
        (
            2,
            "package.name",
            Problem::Identifier(IdentifierError::Exec)
        )
    );
}

#[test]
fn a_dependency_called_exec_or_with_an_invalid_name_is_an_error() {
    let (line, field, problem) = invalid(&with_executable("[dependencies]\nexec = \"1\"\n"));
    assert_eq!(
        (line, field.as_str(), problem),
        (
            9,
            "dependencies.exec",
            Problem::Identifier(IdentifierError::Exec)
        )
    );
    let (_, field, problem) = invalid(&with_executable("[dependencies]\nFFT = \"1\"\n"));
    assert_eq!(field, "dependencies.FFT");
    assert_eq!(
        problem,
        Problem::Identifier(IdentifierError::Name("FFT".into()))
    );
}

#[test]
fn invalid_names_of_executables_profiles_and_packages_are_errors() {
    let (_, field, problem) =
        invalid("[package]\nname = \"p\"\n[[executable]]\nname = \"Bench\"\nmain = \"a.sac\"\n");
    assert_eq!(field, "executable.name");
    assert_eq!(
        problem,
        Problem::Identifier(IdentifierError::Name("Bench".into()))
    );
    let (line, field, problem) = invalid(&with_executable("[profile.default]\nsac2c = []\n"));
    assert_eq!(
        (line, field.as_str(), problem),
        (
            8,
            "profile.default",
            Problem::Identifier(IdentifierError::Default)
        )
    );
    let (_, field, problem) = invalid(&with_executable("[profile.Fast]\nsac2c = []\n"));
    assert_eq!(field, "profile.Fast");
    assert_eq!(
        problem,
        Problem::Identifier(IdentifierError::Name("Fast".into()))
    );
    let (line, field, problem) = invalid("[packages]\nfft2d = \"fft2d\"\nBlas = \"blas\"\n");
    assert_eq!(
        (line, field.as_str(), problem),
        (
            3,
            "packages.Blas",
            Problem::Identifier(IdentifierError::Name("Blas".into()))
        )
    );
}

#[test]
fn a_profile_called_exec_is_an_error_that_names_profiles() {
    let (line, field, problem) = invalid(&with_executable("[profile.exec]\nsac2c = []\n"));
    assert_eq!(
        (line, field.as_str(), &problem),
        (
            8,
            "profile.exec",
            &Problem::Identifier(IdentifierError::ExecProfile)
        )
    );
    assert_eq!(
        problem.to_string(),
        "`exec` is not a profile name, because profiles follow the rules for package names"
    );
}

#[test]
fn two_executables_with_the_same_name_are_an_error() {
    let (line, field, problem) = invalid(&with_executable(
        "[[executable]]\nname = \"p\"\nmain = \"other.sac\"\n",
    ));
    assert_eq!((line, field.as_str()), (9, "executable.name"));
    assert!(matches!(problem, Problem::DuplicateExecutable(name) if name.as_str() == "p"));
}

#[test]
fn a_profile_that_is_not_in_the_file_is_an_error() {
    let (line, field, problem) = invalid(
        "[package]\nname = \"p\"\n[[executable]]\nname = \"a\"\nmain = \"a.sac\"\nprofile = \"release\"\n[profile.fast]\nsac2c = []\n",
    );
    assert_eq!((line, field.as_str()), (6, "executable.profile"));
    assert!(matches!(problem, Problem::UnknownProfile(name) if name.as_str() == "release"));
}

// Paths in the package.

#[test]
fn paths_that_leave_the_package_are_errors() {
    let cases = [
        (
            "[library]\ndirs = \"../src\"\n",
            "library.dirs",
            "../src",
            PathProblem::Parent,
        ),
        (
            "[library]\ndirs = [\"src\", \"a/../../b\"]\n",
            "library.dirs",
            "a/../../b",
            PathProblem::Parent,
        ),
        (
            "[library]\ndirs = \"/src\"\n",
            "library.dirs",
            "/src",
            PathProblem::Absolute,
        ),
        (
            "[library]\ndirs = \"\"\n",
            "library.dirs",
            "",
            PathProblem::Empty,
        ),
        (
            "[[executable]]\nname = \"a\"\nmain = \"../a.sac\"\n",
            "executable.main",
            "../a.sac",
            PathProblem::Parent,
        ),
    ];
    for (rest, expected_field, path, expected) in cases {
        let (line, field, problem) = invalid(&format!("[package]\nname = \"p\"\n{rest}"));
        assert_eq!(
            (line, field.as_str(), problem),
            (
                4 + usize::from(rest.starts_with("[[")),
                expected_field,
                path_problem(path, expected)
            ),
            "{rest}"
        );
    }
}

#[test]
fn build_and_build_in_are_read() {
    let with = package(
        "[package]\nname = \"fft\"\nbuild = \"build.sh\"\nbuild-in = \"./c/\"\n\n[library]\ndirs = \"src\"\n",
    );
    assert_eq!(
        with.build.as_ref().map(PackagePath::as_str),
        Some("build.sh")
    );
    assert_eq!(with.build_in.as_ref().map(PackagePath::as_str), Some("c"));
    let only_build = package(&format!(
        "[package]\nname = \"fft\"\nbuild = \"scripts/build.py\"\n\n{}",
        "[library]\ndirs = \"src\"\n"
    ));
    assert_eq!(
        only_build.build.as_ref().map(PackagePath::as_str),
        Some("scripts/build.py")
    );
    assert_eq!(only_build.build_in, None);
    let without = package(&with_executable(""));
    assert_eq!((without.build, without.build_in), (None, None));
}

#[test]
fn build_and_build_in_must_stay_inside_the_package() {
    let cases = [
        (
            "build = \"../build.sh\"",
            "package.build",
            "../build.sh",
            PathProblem::Parent,
        ),
        (
            "build = \"/build.sh\"",
            "package.build",
            "/build.sh",
            PathProblem::Absolute,
        ),
        ("build = \"\"", "package.build", "", PathProblem::Empty),
        (
            "build = \"build.sh\"\nbuild-in = \"c/../..\"",
            "package.build-in",
            "c/../..",
            PathProblem::Parent,
        ),
        (
            "build = \"build.sh\"\nbuild-in = \"/tmp\"",
            "package.build-in",
            "/tmp",
            PathProblem::Absolute,
        ),
    ];
    for (fields, expected_field, path, expected) in cases {
        let (_, field, problem) = invalid(&format!(
            "[package]\nname = \"p\"\n{fields}\n\n[library]\ndirs = \"src\"\n"
        ));
        assert_eq!(
            (field.as_str(), problem),
            (expected_field, path_problem(path, expected)),
            "{fields}"
        );
    }
}

#[test]
fn build_in_without_build_is_an_error() {
    let (line, field, problem) =
        invalid("[package]\nname = \"p\"\nbuild-in = \"c\"\n\n[library]\ndirs = \"src\"\n");
    assert_eq!(
        (line, field.as_str(), problem),
        (3, "package.build-in", Problem::BuildInWithoutBuild)
    );
}

#[test]
fn build_and_build_in_must_be_strings() {
    let (_, field, problem) =
        invalid("[package]\nname = \"p\"\nbuild = true\n\n[library]\ndirs = \"src\"\n");
    assert_eq!(field, "package.build");
    assert!(matches!(problem, Problem::WrongType { .. }), "{problem:?}");
    let (_, field, problem) = invalid(
        "[package]\nname = \"p\"\nbuild = \"b.sh\"\nbuild-in = [\"c\"]\n\n[library]\ndirs = \"src\"\n",
    );
    assert_eq!(field, "package.build-in");
    assert!(matches!(problem, Problem::WrongType { .. }), "{problem:?}");
}

#[test]
fn a_directory_in_packages_must_be_inside_and_not_the_root() {
    let (line, field, problem) = invalid("[packages]\nfft = \"../fft\"\n");
    assert_eq!(
        (line, field.as_str(), problem),
        (
            2,
            "packages.fft",
            path_problem("../fft", PathProblem::Parent)
        )
    );
    let (_, field, problem) = invalid("[packages]\nfft = \"./\"\n");
    assert_eq!(
        (field.as_str(), problem),
        ("packages.fft", path_problem("./", PathProblem::Root))
    );
}

#[test]
fn packages_must_not_list_the_name_of_the_own_package() {
    let (line, field, problem) = invalid(&with_executable(
        "[packages]\nblas = \"libs/blas\"\np = \"libs/p\"\n",
    ));
    assert_eq!(
        (line, field.as_str(), problem),
        (10, "packages.p", Problem::OwnPackage(name("p")))
    );
    // In a file without `[package]`, any name may be listed.
    let configuration = parse("[packages]\np = \"libs/p\"\n").unwrap();
    assert_eq!(configuration.packages.len(), 1);
}

#[test]
fn an_empty_list_in_dirs_is_an_error() {
    let (line, field, problem) = invalid("[package]\nname = \"p\"\n[library]\ndirs = []\n");
    assert_eq!(
        (line, field.as_str(), problem),
        (4, "library.dirs", Problem::EmptyDirs)
    );
}

#[test]
fn entries_of_dirs_that_overlap_are_errors() {
    let overlap = |inner: &str, outer: &str| Problem::Overlap {
        inner: inner.to_string(),
        outer: outer.to_string(),
    };
    let cases = [
        ("[\"src\", \"src/a\"]", overlap("src/a", "src")),
        (
            "[\"src/a/Foo.sac\", \"src\"]",
            overlap("src/a/Foo.sac", "src"),
        ),
        ("[\"src\", \"./src/\"]", overlap("./src/", "src")),
        ("[\"lib\", \".\"]", overlap("lib", ".")),
    ];
    for (dirs, expected) in cases {
        let (line, field, problem) = invalid(&format!(
            "[package]\nname = \"p\"\n[library]\ndirs = {dirs}\n"
        ));
        assert_eq!(
            (line, field.as_str(), problem),
            (4, "library.dirs", expected),
            "{dirs}"
        );
    }
    // A shared beginning of a name is no overlap.
    package("[package]\nname = \"p\"\n[library]\ndirs = [\"src\", \"src2\", \"src.sac\"]\n");
}

// Dependencies.

#[test]
fn git_urls_that_are_refused_are_errors() {
    let cases = [
        ("-upload-pack=touch", Refusal::StartsWithDash),
        ("ext::sh -c touch% /tmp/x", Refusal::Transport("ext".into())),
        (
            "http://gitlab.com/sac/fft.git",
            Refusal::Scheme("http".into()),
        ),
        ("-oProxyCommand=x@host:fft", Refusal::StartsWithDash),
        ("git@-oProxyCommand=x:fft", Refusal::ScpDash),
        ("../fft", Refusal::RelativePath),
    ];
    for (url, expected) in cases {
        let problem = invalid_dependency(
            &format!("{{ git = \"{url}\", version = \"1\" }}"),
            "dependencies.d.git",
        );
        match problem {
            Problem::GitUrl(error) => {
                assert_eq!(error.url, url);
                assert_eq!(error.reason, expected, "{url}");
            }
            other => panic!("{url}: {other:?}"),
        }
    }
}

#[test]
fn a_rev_that_is_not_a_full_commit_is_an_error() {
    for rev in [
        &COMMIT[..39],
        &format!("{}g", &COMMIT[..39]),
        "main",
        &format!("{COMMIT}0"),
    ] {
        let problem = invalid_dependency(
            &format!("{{ git = \"/srv/fft\", rev = \"{rev}\" }}"),
            "dependencies.d.rev",
        );
        assert_eq!(
            problem,
            Problem::Identifier(IdentifierError::Commit(rev.to_string()))
        );
    }
    let long = "a".repeat(64);
    assert!(matches!(
        dependency(&format!("{{ git = \"/srv/fft\", rev = \"{long}\" }}")),
        Dependency::Git { reference: GitReference::Rev(commit), .. } if commit.as_str() == long
    ));
}

#[test]
fn a_branch_that_is_not_a_valid_ref_name_is_an_error() {
    for branch in ["a..b", "x:y", "", "-x/.hidden", "feature.lock"] {
        let problem = invalid_dependency(
            &format!("{{ git = \"/srv/fft\", branch = \"{branch}\" }}"),
            "dependencies.d.branch",
        );
        assert!(
            matches!(&problem, Problem::Identifier(IdentifierError::RefName { name, .. }) if name == branch),
            "{branch}: {problem:?}"
        );
    }
}

#[test]
fn the_sources_and_versions_of_a_dependency_exclude_each_other() {
    let cases = [
        (
            "{ git = \"/srv/fft\", relative-path = \"../fft\", version = \"1\" }",
            "dependencies.d.relative-path",
            Problem::Conflict("git", "relative-path"),
        ),
        (
            "{ relative-path = \"../fft\", absolute-path = \"/fft\" }",
            "dependencies.d.absolute-path",
            Problem::Conflict("relative-path", "absolute-path"),
        ),
        (
            "{ git = \"/srv/fft\", version = \"1\", branch = \"main\" }",
            "dependencies.d.branch",
            Problem::Conflict("version", "branch"),
        ),
        (
            &format!("{{ git = \"/srv/fft\", branch = \"main\", rev = \"{COMMIT}\" }}"),
            "dependencies.d.rev",
            Problem::Conflict("branch", "rev"),
        ),
        (
            "{ version = \"1\", branch = \"main\" }",
            "dependencies.d.branch",
            Problem::NotForKind {
                field: "branch",
                kind: "without `git`",
            },
        ),
        (
            &format!("{{ rev = \"{COMMIT}\" }}"),
            "dependencies.d.rev",
            Problem::NotForKind {
                field: "rev",
                kind: "without `git`",
            },
        ),
        (
            "{ relative-path = \"../fft\", version = \"1\" }",
            "dependencies.d.version",
            Problem::NotForKind {
                field: "version",
                kind: "on a path",
            },
        ),
        (
            "{ absolute-path = \"/fft\", branch = \"main\" }",
            "dependencies.d.branch",
            Problem::NotForKind {
                field: "branch",
                kind: "on a path",
            },
        ),
        (
            "{ git = \"/srv/fft\" }",
            "dependencies.d.git",
            Problem::NoGitReference,
        ),
    ];
    for (value, field, expected) in cases {
        assert_eq!(invalid_dependency(value, field), expected, "{value}");
    }
}

#[test]
fn paths_of_dependencies_follow_their_rules() {
    let cases = [
        (
            "{ relative-path = \"/fft\" }",
            "dependencies.d.relative-path",
            "/fft",
            PathProblem::Absolute,
        ),
        (
            "{ relative-path = \"\" }",
            "dependencies.d.relative-path",
            "",
            PathProblem::Empty,
        ),
        (
            "{ absolute-path = \"fft\" }",
            "dependencies.d.absolute-path",
            "fft",
            PathProblem::NotAbsolute,
        ),
    ];
    for (value, field, path, expected) in cases {
        assert_eq!(
            invalid_dependency(value, field),
            path_problem(path, expected),
            "{value}"
        );
    }
}

// The text of the errors.

#[test]
fn an_error_names_the_file_the_line_and_the_field_and_its_causes() {
    let error = parse(&with_executable(
        "[dependencies]\nfft = { git = \"ext::sh\", version = \"1\" }\n",
    ))
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        format!("`{PATH}`, line 9: invalid `dependencies.fft.git`")
    );
    let mut causes = Vec::new();
    let mut cause = std::error::Error::source(&error);
    while let Some(error) = cause {
        causes.push(error.to_string());
        cause = error.source();
    }
    assert_eq!(
        causes,
        [
            "the URL `ext::sh` is refused",
            "it has the form `ext::<address>`, for which `git` runs a helper program",
        ]
    );
    let error = parse("[dependecies]\n").unwrap_err();
    assert_eq!(
        error.to_string(),
        format!("`{PATH}`, line 1: invalid `dependecies`")
    );
    assert_eq!(
        std::error::Error::source(&error).unwrap().to_string(),
        "it is not a table or field of `KnapSaC.toml`"
    );
    let error = parse("a = \n").unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with(&format!("`{PATH}`, line 1: this is not valid TOML: ")),
        "{error}"
    );
}

// Property tests.

/// Pieces of a `KnapSaC.toml`, valid and invalid, which the property test
/// puts together.
const PIECES: &[&str] = &[
    "[package]\n",
    "name = \"p\"\n",
    "name = \"exec\"\n",
    "[library]\n",
    "dirs = \"src\"\n",
    "dirs = [\"a\", \"a/b\"]\n",
    "dirs = []\n",
    "[[executable]]\n",
    "main = \"../m.sac\"\n",
    "main = \"m.sac\"\n",
    "profile = \"fast\"\n",
    "[profile.fast]\n",
    "sac2c = [\"-O3\"]\n",
    "[dependencies]\n",
    "fft = \"1\"\n",
    "fft = { git = \"/srv/fft\", branch = \"a..b\" }\n",
    "fft = { git = \"https://x/y\", rev = \"3147391d946bb4b6c68edd901f2add6ac1f31f8c\" }\n",
    "fft = { relative-path = \"../fft\", version = \"1\" }\n",
    "fft.git = \"x\"\n",
    "[packages]\n",
    "blas = \"libs/blas\"\n",
    "[dependencies.fft]\n",
    "x = [1, 2.5, true, 1979-05-27]\n",
    "= \"\n",
    "]]\n",
];

proptest! {
    #![proptest_config(crate::testing::proptest_config::config())]

    #[test]
    fn reading_any_text_never_panics(text in ".*") {
        let _ = parse(&text);
    }

    #[test]
    fn reading_pieces_of_a_file_never_panics(
        pieces in proptest::collection::vec(proptest::sample::select(PIECES), 0..20)
    ) {
        let _ = parse(&pieces.concat());
    }
}

#[test]
fn a_requirement_that_is_not_valid_is_an_error_with_its_line() {
    let cases = [
        ("\"one\"", "dependencies.d", "one"),
        ("{ version = \"1.x.y\" }", "dependencies.d.version", "1.x.y"),
        (
            "{ git = \"/srv/fft\", version = \">=1 <2\" }",
            "dependencies.d.version",
            ">=1 <2",
        ),
    ];
    for (value, field, requirement) in cases {
        match invalid_dependency(value, field) {
            Problem::Requirement {
                requirement: found,
                reason,
            } => {
                assert_eq!(found, requirement);
                assert_eq!(
                    reason,
                    semver::VersionReq::parse(requirement)
                        .unwrap_err()
                        .to_string()
                );
            }
            other => panic!("{value}: {other:?}"),
        }
    }
    let error = parse(&with_executable("[dependencies]\nfft = \"one\"\n")).unwrap_err();
    assert_eq!(
        error.to_string(),
        "`/project/KnapSaC.toml`, line 9: invalid `dependencies.fft`"
    );
    assert_eq!(
        std::error::Error::source(&error).unwrap().to_string(),
        "`one` is not a valid version requirement: unexpected character 'o' while parsing major version number"
    );
}
