use crate::file_access::{self, FileAccessError};
use crate::project::{ProjectError, find_project};
use crate::testing::TestDir;

#[test]
fn the_project_is_found_in_the_current_directory() {
    let dir = TestDir::new();
    dir.file("KnapSaC.toml", "");
    assert_eq!(find_project(dir.path()).unwrap(), dir.path());
}

#[test]
fn the_project_is_found_from_a_subdirectory() {
    let dir = TestDir::new();
    dir.file("KnapSaC.toml", "");
    let deep = dir.path().join("src/a/b");
    file_access::create_dir_all(&deep).unwrap();
    assert_eq!(find_project(&deep).unwrap(), dir.path());
}

#[test]
fn the_nearest_project_is_used() {
    let dir = TestDir::new();
    dir.file("KnapSaC.toml", "");
    let inner = dir.path().join("packages/inner");
    file_access::create_dir_all(&inner.join("src")).unwrap();
    file_access::write(&inner.join("KnapSaC.toml"), "").unwrap();
    assert_eq!(find_project(&inner.join("src")).unwrap(), inner);
}

#[test]
fn without_a_project_the_error_suggests_knapsac_init() {
    let dir = TestDir::new();
    let src = dir.dir("src");
    let error = find_project(&src).unwrap_err();
    assert!(
        matches!(&error, ProjectError::NotFound { dir } if *dir == src),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        format!(
            "could not find `KnapSaC.toml` in `{}` or any parent directory",
            src.display()
        )
    );
    assert_eq!(
        error.details(),
        ["To make this directory into a new project, run `knapsac init`."]
    );
}

#[test]
fn a_current_directory_outside_the_test_directories_is_refused() {
    let error = find_project(std::path::Path::new("/")).unwrap_err();
    assert!(
        matches!(
            error,
            ProjectError::FileAccess(FileAccessError::Outside { .. })
        ),
        "{error:?}"
    );
}
