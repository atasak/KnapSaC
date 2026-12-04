use std::path::Path;

use crate::file_access;
use crate::manifest::configuration::{ConfigurationError, Dependency};
use crate::manifest::identifiers::PackageName;
use crate::project::dependency::{DependencyError, normalize, path_package};
use crate::testing::TestDir;

fn name(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

/// Writes `text` as the `KnapSaC.toml` of the new directory `dir`.
fn package(test_dir: &TestDir, dir: &str, text: &str) -> std::path::PathBuf {
    let path = test_dir.dir(dir);
    file_access::write(&path.join("KnapSaC.toml"), text).unwrap();
    path
}

const UTILS: &str = "[package]\nname = \"utils\"\n\n[library]\ndirs = \"src\"\n";

#[test]
fn a_relative_and_an_absolute_path() {
    let dir = TestDir::new();
    let utils = package(&dir, "utils", UTILS);
    let project = dir.dir("project");
    let relative = path_package(&project, &name("utils"), Path::new("../utils")).unwrap();
    assert_eq!(relative.dir, utils);
    assert_eq!(relative.package.name, name("utils"));
    let absolute = path_package(&project, &name("utils"), &utils).unwrap();
    assert_eq!(absolute.dir, utils);
    assert_eq!(absolute.package, relative.package);
}

#[test]
fn a_path_package_may_have_path_and_branch_dependencies() {
    let dir = TestDir::new();
    let text = format!(
        "{UTILS}\n[dependencies]\nmore = {{ relative-path = \"../more\" }}\nplot = {{ git = \"/plot\", branch = \"main\" }}\nblas = {{ git = \"/blas\", rev = \"{}\" }}\n",
        "a".repeat(40)
    );
    package(&dir, "utils", &text);
    let more = package(
        &dir,
        "more",
        "[package]\nname = \"more\"\n\n[library]\ndirs = \"src\"\n",
    );
    let project = dir.dir("project");
    let utils = path_package(&project, &name("utils"), Path::new("../utils")).unwrap();
    let dependencies = &utils.package.dependencies;
    assert_eq!(dependencies.len(), 3);
    // The path of its own path dependency is relative to its directory.
    let Dependency::RelativePath(path) = &dependencies[&name("more")] else {
        panic!("{dependencies:?}");
    };
    let found = path_package(&utils.dir, &name("more"), path).unwrap();
    assert_eq!(
        file_access::read(&found.dir.join("KnapSaC.toml")).unwrap(),
        file_access::read(&more.join("KnapSaC.toml")).unwrap()
    );
}

#[test]
fn a_directory_without_a_file_is_an_error() {
    let dir = TestDir::new();
    let project = dir.dir("project");
    dir.dir("empty");
    for path in ["../empty", "../missing"] {
        match path_package(&project, &name("utils"), Path::new(path)) {
            Err(error @ DependencyError::NoFile { .. }) => assert_eq!(
                error.to_string(),
                format!(
                    "the path dependency utils of `{}` is `{}`, which has no KnapSaC.toml",
                    project.display(),
                    dir.path().join(&path[3..]).display()
                )
            ),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn another_name_is_an_error() {
    let dir = TestDir::new();
    package(&dir, "utils", UTILS);
    package(&dir, "only-packages", "[packages]\nutils = \"utils\"\n");
    let project = dir.dir("project");
    match path_package(&project, &name("tools"), Path::new("../utils")) {
        Err(error @ DependencyError::OtherName { .. }) => assert_eq!(
            error.to_string(),
            format!(
                "the path dependency tools of `{}` is `{}`, whose KnapSaC.toml is that of utils",
                project.display(),
                dir.path().join("utils").display()
            )
        ),
        other => panic!("{other:?}"),
    }
    match path_package(&project, &name("utils"), Path::new("../only-packages")) {
        Err(error @ DependencyError::OtherName { found: None, .. }) => {
            assert!(error.to_string().ends_with("has no [package]"), "{error}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_file_that_is_not_valid_is_an_error() {
    let dir = TestDir::new();
    package(&dir, "utils", "[package]\nname = \"utils\"\n");
    let project = dir.dir("project");
    match path_package(&project, &name("utils"), Path::new("../utils")) {
        Err(DependencyError::Configuration(ConfigurationError::Invalid { .. })) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_path_is_read_from_its_directory_without_dot_dot_as_text() {
    let dir = TestDir::new();
    let a = dir.dir("a");
    let elsewhere = dir.dir("elsewhere");
    for (parent, dirs) in [(&a, "src"), (&elsewhere, "other")] {
        file_access::create_dir_all(&parent.join("b")).unwrap();
        file_access::create_dir_all(&parent.join("inner")).unwrap();
        let text = format!("[package]\nname = \"utils\"\n\n[library]\ndirs = \"{dirs}\"\n");
        file_access::write(&parent.join("b/KnapSaC.toml"), &text).unwrap();
    }
    // `a/link` points to `elsewhere/inner`, so the system would read
    // `a/link/../b` from `elsewhere/b`, another package `utils`.
    std::os::unix::fs::symlink(elsewhere.join("inner"), a.join("link")).unwrap();
    let project = dir.dir("project");
    let found = path_package(&project, &name("utils"), &a.join("link/../b")).unwrap();
    assert_eq!(found.dir, a.join("b"));
    let b = path_package(&project, &name("utils"), &a.join("b")).unwrap();
    let other = path_package(&project, &name("utils"), &elsewhere.join("b")).unwrap();
    assert_eq!(found.package, b.package);
    assert_ne!(found.package, other.package);
    let relative = path_package(&a, &name("utils"), Path::new("./link/../b")).unwrap();
    assert_eq!(relative.dir, a.join("b"));
}

#[test]
fn normalize_removes_dot_and_dot_dot_as_text() {
    assert_eq!(
        normalize(Path::new("/x/a/./link/../b/")),
        Path::new("/x/a/b")
    );
    assert_eq!(normalize(Path::new("/x/../../y")), Path::new("/y"));
}
