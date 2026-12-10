use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::file_access::{self, FileAccessError};
use crate::manifest::configuration::{Configuration, Package};
use crate::manifest::identifiers::IdentifierError;
use crate::project::library::{LibraryError, find_modules};
use crate::testing::TestDir;

/// A package directory `package` in `dir`, with a `KnapSaC.toml` for the
/// package `matrix` that ends in `rest`, and the given files.
fn package_dir(dir: &TestDir, rest: &str, files: &[&str]) -> (PathBuf, Package) {
    let root = dir.dir("package");
    let path = root.join("KnapSaC.toml");
    file_access::write(&path, format!("[package]\nname = \"matrix\"\n\n{rest}")).unwrap();
    for file in files {
        let file = root.join(file);
        file_access::create_dir_all(file.parent().unwrap()).unwrap();
        file_access::write(&file, "").unwrap();
    }
    let package = Configuration::read(&path).unwrap().package.unwrap();
    (root, package)
}

fn library(dirs: &str) -> String {
    format!("[library]\ndirs = {dirs}\n")
}

/// The modules and their files.
fn modules(root: &Path, package: &Package) -> BTreeMap<String, String> {
    find_modules(root, package)
        .unwrap_or_else(|error| panic!("{error}: {error:?}"))
        .into_iter()
        .map(|(name, path)| (name.to_string(), path.to_string()))
        .collect()
}

fn pairs(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

fn symlink(target: &str, link: &Path) {
    file_access::check_path(link).unwrap();
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[test]
fn the_modules_are_the_sac_files_of_the_directories_and_the_listed_files() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &library(r#"["src/linalg", "src/solvers", "contrib/Blas.sac"]"#),
        &[
            "src/linalg/Matrix.sac",
            "src/solvers/Lu.sac",
            "src/other/Other.sac",
            "contrib/Blas.sac",
            "contrib/Unused.sac",
        ],
    );
    assert_eq!(
        modules(&root, &package),
        pairs(&[
            ("Blas", "contrib/Blas.sac"),
            ("Lu", "src/solvers/Lu.sac"),
            ("Matrix", "src/linalg/Matrix.sac"),
        ])
    );
}

#[test]
fn a_module_in_a_nested_subdirectory_is_named_after_its_file_alone() {
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &library("\"src\""), &["src/linalg/solve/Solve.sac"]);
    assert_eq!(
        modules(&root, &package),
        pairs(&[("Solve", "src/linalg/solve/Solve.sac")])
    );
}

#[test]
fn other_files_in_a_library_directory_are_left_out() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &library("\"src\""),
        &[
            "src/Foo.sac",
            "src/README.md",
            "src/foo.h",
            "src/Foo.SAC",
            "src/sac",
        ],
    );
    assert_eq!(modules(&root, &package), pairs(&[("Foo", "src/Foo.sac")]));
}

#[test]
fn the_package_directory_itself_can_be_the_library() {
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &library("\".\""), &["Foo.sac", "sub/Bar.sac"]);
    assert_eq!(
        modules(&root, &package),
        pairs(&[("Bar", "sub/Bar.sac"), ("Foo", "Foo.sac")])
    );
}

#[test]
fn a_package_without_a_library_has_no_modules() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        "[[executable]]\nname = \"bench\"\nmain = \"src/main.sac\"\n",
        &["src/main.sac"],
    );
    assert!(find_modules(&root, &package).unwrap().is_empty());
}

#[test]
fn a_sac_file_whose_name_is_not_a_module_name_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &library("\"src\""), &["src/my-module.sac"]);
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(
            &error,
            LibraryError::ModuleName { path, source: IdentifierError::Module(name), .. }
                if path.as_str() == "src/my-module.sac" && name == "my-module"
        ),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "`src/my-module.sac` in the library of matrix is not named after a module"
    );
}

#[test]
fn a_listed_sac_file_whose_name_is_not_a_module_name_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &library("\"2d.sac\""), &["2d.sac"]);
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::ModuleName { path, .. } if path.as_str() == "2d.sac"),
        "{error:?}"
    );
}

#[test]
fn an_entry_that_is_a_file_without_sac_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &library("\"src/Blas.c\""), &["src/Blas.c"]);
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::NotSac { entry, .. } if entry.as_str() == "src/Blas.c"),
        "{error:?}"
    );
}

#[test]
fn a_missing_entry_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &library("\"src\""), &[]);
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(
            &error,
            LibraryError::FileAccess(FileAccessError::Io { path, .. }) if *path == root.join("src")
        ),
        "{error:?}"
    );
}

#[test]
fn a_symbolic_link_in_a_library_directory_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &library("\"src\""), &["src/Foo.sac", "other/Bar.sac"]);
    symlink("../other/Bar.sac", &root.join("src/Bar.sac"));
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::SymbolicLink { path, .. } if path.as_str() == "src/Bar.sac"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "`src/Bar.sac` in the package matrix is a symbolic link, which KnapSaC does not follow"
    );
}

#[test]
fn a_symbolic_link_to_a_directory_in_a_library_directory_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &library("\"src\""), &["src/Foo.sac", "other/Bar.sac"]);
    symlink("../other", &root.join("src/other"));
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::SymbolicLink { path, .. } if path.as_str() == "src/other"),
        "{error:?}"
    );
}

#[test]
fn a_fifo_in_a_library_directory_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &library("\"src\""), &["src/Foo.sac"]);
    let fifo = root.join("src/pipe");
    file_access::check_path(&fifo).unwrap();
    let status = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap();
    assert!(status.success(), "test setup: mkfifo failed");
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::NotAFileOrDirectory { path, .. } if path.as_str() == "src/pipe"),
        "{error:?}"
    );
}

#[test]
fn an_entry_of_dirs_that_is_a_symbolic_link_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &library("[\"src\", \"Blas.sac\"]"),
        &["real/Foo.sac", "contrib/Blas.sac"],
    );
    symlink("real", &root.join("src"));
    symlink("contrib/Blas.sac", &root.join("Blas.sac"));
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::SymbolicLink { path, .. } if path.as_str() == "src"),
        "{error:?}"
    );
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &library("\"Blas.sac\""), &["contrib/Blas.sac"]);
    symlink("contrib/Blas.sac", &root.join("Blas.sac"));
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::SymbolicLink { path, .. } if path.as_str() == "Blas.sac"),
        "{error:?}"
    );
}

#[test]
fn an_entry_of_dirs_with_a_symbolic_link_on_its_way_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &library("\"src/linalg\""), &["real/linalg/Foo.sac"]);
    symlink("real", &root.join("src"));
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::SymbolicLink { path, .. } if path.as_str() == "src"),
        "{error:?}"
    );
}

#[test]
fn a_main_that_is_a_symbolic_link_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        "[[executable]]\nname = \"bench\"\nmain = \"bench.sac\"\n",
        &["src/bench.sac"],
    );
    symlink("src/bench.sac", &root.join("bench.sac"));
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::SymbolicLink { path, .. } if path.as_str() == "bench.sac"),
        "{error:?}"
    );
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        "[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\n",
        &["real/bench.sac"],
    );
    symlink("real", &root.join("src"));
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::SymbolicLink { path, .. } if path.as_str() == "src"),
        "{error:?}"
    );
}

#[test]
fn a_main_that_is_not_a_file_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        "[[executable]]\nname = \"bench\"\nmain = \"src\"\n",
        &["src/bench.sac"],
    );
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::MainNotAFile { main, .. } if main.as_str() == "src"),
        "{error:?}"
    );
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        "[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\n",
        &[],
    );
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(error, LibraryError::FileAccess(FileAccessError::Io { .. })),
        "{error:?}"
    );
}

#[test]
fn a_main_in_the_library_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &format!(
            "{}\n[[executable]]\nname = \"bench\"\nmain = \"./src/app/Bench.sac\"\n",
            library("\"src\"")
        ),
        &["src/Foo.sac", "src/app/Bench.sac"],
    );
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(
            &error,
            LibraryError::MainInLibrary { executable, main, .. }
                if executable.as_str() == "bench" && main.as_str() == "src/app/Bench.sac"
        ),
        "{error:?}"
    );
}

#[test]
fn a_main_next_to_the_library_is_accepted() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &format!(
            "{}\n[[executable]]\nname = \"bench\"\nmain = \"app/main.sac\"\n",
            library("\"src\"")
        ),
        &["src/Foo.sac", "app/main.sac"],
    );
    assert_eq!(modules(&root, &package), pairs(&[("Foo", "src/Foo.sac")]));
}

/// The fields of `[package]` for a build script, then a library `src`.
fn with_build(fields: &str) -> String {
    format!("{fields}\n\n{}", library("\"src\""))
}

#[test]
fn a_build_script_and_its_directory_are_accepted() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &with_build("build = \"build.sh\"\nbuild-in = \"c\""),
        &["src/Fft.sac", "build.sh", "c/twiddle.c"],
    );
    assert_eq!(modules(&root, &package), pairs(&[("Fft", "src/Fft.sac")]));
}

#[test]
fn a_build_script_that_is_missing_or_not_a_file_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &with_build("build = \"build.sh\""), &["src/Fft.sac"]);
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(error, LibraryError::FileAccess(FileAccessError::Io { .. })),
        "{error:?}"
    );
    for build in ["src", "."] {
        let dir = TestDir::new();
        let (root, package) = package_dir(
            &dir,
            &with_build(&format!("build = \"{build}\"")),
            &["src/Fft.sac"],
        );
        let error = find_modules(&root, &package).unwrap_err();
        assert!(
            matches!(&error, LibraryError::BuildNotAFile { build: found, .. } if found.as_str() == build),
            "{build}: {error:?}"
        );
    }
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &with_build("build = \"src\""), &["src/Fft.sac"]);
    assert_eq!(
        find_modules(&root, &package).unwrap_err().to_string(),
        "the build script of matrix, `src`, is not a regular file"
    );
}

#[test]
fn a_build_script_that_is_a_symbolic_link_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &with_build("build = \"build.sh\""),
        &["src/Fft.sac", "scripts/build.sh"],
    );
    symlink("scripts/build.sh", &root.join("build.sh"));
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::SymbolicLink { path, .. } if path.as_str() == "build.sh"),
        "{error:?}"
    );
    // A link on the way counts too.
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &with_build("build = \"tools/build.sh\""),
        &["src/Fft.sac", "scripts/build.sh"],
    );
    symlink("scripts", &root.join("tools"));
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::SymbolicLink { path, .. } if path.as_str() == "tools"),
        "{error:?}"
    );
}

#[test]
fn a_build_in_that_is_missing_a_link_or_not_a_directory_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &with_build("build = \"build.sh\"\nbuild-in = \"c\""),
        &["src/Fft.sac", "build.sh"],
    );
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(error, LibraryError::FileAccess(FileAccessError::Io { .. })),
        "{error:?}"
    );
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &with_build("build = \"build.sh\"\nbuild-in = \"build.sh\""),
        &["src/Fft.sac", "build.sh"],
    );
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::BuildInNotADirectory { dir, .. } if dir.as_str() == "build.sh"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "the `build-in` of matrix, `build.sh`, is not a directory"
    );
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &with_build("build = \"build.sh\"\nbuild-in = \"c\""),
        &["src/Fft.sac", "build.sh", "native/twiddle.c"],
    );
    symlink("native", &root.join("c"));
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::SymbolicLink { path, .. } if path.as_str() == "c"),
        "{error:?}"
    );
}

#[test]
fn a_build_in_must_not_take_in_target_or_git() {
    for (build_in, existing, reserved) in [
        (".", "target/x", "target"),
        (".", ".git", ".git"),
        ("target", "target/x", "target"),
        ("target/c", "target/c/x", "target"),
        (".git", ".git/HEAD", ".git"),
    ] {
        let dir = TestDir::new();
        let (root, package) = package_dir(
            &dir,
            &with_build(&format!("build = \"build.sh\"\nbuild-in = \"{build_in}\"")),
            &["src/Fft.sac", "build.sh", existing],
        );
        let error = find_modules(&root, &package).unwrap_err();
        assert!(
            matches!(
                &error,
                LibraryError::BuildInReserved { dir, reserved: found, .. }
                    if dir.as_str() == build_in && *found == reserved
            ),
            "{build_in}: {error:?}"
        );
    }
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &with_build("build = \"build.sh\"\nbuild-in = \"target\""),
        &["src/Fft.sac", "build.sh", "target/x"],
    );
    assert_eq!(
        find_modules(&root, &package).unwrap_err().to_string(),
        "the `build-in` of matrix, `target`, takes in the package's `target`"
    );
    // The package's directory is accepted without `target/` and `.git`.
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &with_build("build = \"build.sh\"\nbuild-in = \".\""),
        &["src/Fft.sac", "build.sh"],
    );
    assert_eq!(modules(&root, &package), pairs(&[("Fft", "src/Fft.sac")]));
}

#[test]
fn the_library_must_not_take_in_target_or_git() {
    for (dirs, existing, reserved) in [
        ("\".\"", "target/x", "target"),
        ("\".\"", ".git/HEAD", ".git"),
        ("\"target\"", "target/Foo.sac", "target"),
        ("\"target/debug\"", "target/debug/Foo.sac", "target"),
        ("\".git\"", ".git/HEAD", ".git"),
    ] {
        let dir = TestDir::new();
        let (root, package) = package_dir(&dir, &library(dirs), &["Foo.sac", existing]);
        let error = find_modules(&root, &package).unwrap_err();
        assert!(
            matches!(&error, LibraryError::Reserved { reserved: found, .. } if *found == reserved),
            "{dirs}: {error:?}"
        );
    }
    // A `.git` file, as in a worktree, counts too.
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &library("\".\""), &["Foo.sac", ".git"]);
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::Reserved { dir, reserved: ".git", .. } if dir.as_str() == "."),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "`.` in `dirs` of the library of matrix takes in the package's `.git`"
    );
}

#[test]
fn a_directory_with_its_own_knapsac_toml_in_the_library_is_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &library("\"src\""),
        &[
            "src/Foo.sac",
            "src/vendor/blas/KnapSaC.toml",
            "src/vendor/blas/Blas.sac",
        ],
    );
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::OtherPackage { dir, .. } if dir.as_str() == "src/vendor/blas"),
        "{error:?}"
    );
    let dir = TestDir::new();
    let (root, package) = package_dir(&dir, &library("\"blas\""), &["blas/KnapSaC.toml"]);
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::OtherPackage { dir, .. } if dir.as_str() == "blas"),
        "{error:?}"
    );
}

#[test]
fn two_modules_with_the_same_name_are_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &library("\"src\""),
        &["src/a/Foo.sac", "src/b/Foo.sac"],
    );
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(&error, LibraryError::DuplicateModule { .. }),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "the library of matrix has two modules Foo: src/a/Foo.sac and src/b/Foo.sac"
    );
}

#[test]
fn two_modules_whose_names_differ_only_in_case_are_an_error() {
    let dir = TestDir::new();
    let (root, package) = package_dir(
        &dir,
        &library("[\"a\", \"b\"]"),
        &["a/Foo.sac", "b/foo.sac"],
    );
    let error = find_modules(&root, &package).unwrap_err();
    assert!(
        matches!(
            &error,
            LibraryError::CaseClash { first_name, second_name, .. }
                if first_name.as_str() == "Foo" && second_name.as_str() == "foo"
        ),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "the library of matrix has modules Foo and foo, whose names differ only in case: a/Foo.sac and b/foo.sac"
    );
}
