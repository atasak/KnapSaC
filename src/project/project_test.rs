use std::sync::mpsc;
use std::time::Duration;

use crate::file_access::{self, FileAccessError};
use crate::output::{Output, Verbosity};
use crate::project::{ProjectError, ProjectLock, find_project, read_project};
use crate::testing::{OutputBuffer, TestDir, no_output};

#[test]
fn the_project_lock_creates_target_with_only_build_lock() {
    let dir = TestDir::new();
    dir.file("KnapSaC.toml", "");
    let _lock = ProjectLock::take(dir.path(), &no_output()).unwrap();
    let names = file_access::read_dir(&dir.path().join("target")).unwrap();
    assert_eq!(names, [dir.path().join("target/build.lock")]);
}

#[test]
fn the_project_lock_waits_for_another_holder_and_says_so() {
    let dir = TestDir::new();
    let first = ProjectLock::take(dir.path(), &no_output()).unwrap();
    let path = dir.path().to_path_buf();
    let buffer = OutputBuffer::default();
    let thread_buffer = buffer.clone();
    let (taken, has_taken) = mpsc::channel();
    let waiter = std::thread::spawn(move || {
        let output = Output::to_writer(Verbosity::Normal, false, Box::new(thread_buffer));
        let lock = ProjectLock::take(&path, &output).unwrap();
        taken.send(()).unwrap();
        drop(lock);
    });
    // The second lock says that it waits, and waits while the first is held.
    for _ in 0..1000 {
        if !buffer.text().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(has_taken.recv_timeout(Duration::from_millis(100)).is_err());
    drop(first);
    has_taken.recv_timeout(Duration::from_secs(10)).unwrap();
    waiter.join().unwrap();
    assert_eq!(
        buffer.text(),
        "Waiting for another KnapSaC process that uses this project\n"
    );
}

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
fn a_project_with_only_packages_describes_no_package() {
    let cases: [(&str, &[&str]); 4] = [
        (
            "[packages]\nfft2d = \"libs/fft2d\"\nblas = \"libs/blas\"\nlapack = \"libs/lapack\"\n",
            &[
                "It lists the packages blas, fft2d and lapack. Run KnapSaC in the directory of one of them.",
            ],
        ),
        (
            "[packages]\nfft2d = \"libs/fft2d\"\nblas = \"libs/blas\"\n",
            &["It lists the packages blas and fft2d. Run KnapSaC in the directory of one of them."],
        ),
        (
            "[packages]\nblas = \"libs/blas\"\n",
            &["It lists the package blas. Run KnapSaC in its directory."],
        ),
        ("[packages]\n", &[]),
    ];
    for (text, details) in cases {
        let dir = TestDir::new();
        let file = dir.file("KnapSaC.toml", text);
        let error = read_project(dir.path()).unwrap_err();
        assert!(
            matches!(&error, ProjectError::NoPackage { .. }),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            format!(
                "`{}` has no [package], so it describes no package to build",
                file.display()
            )
        );
        assert_eq!(error.details(), details, "{text}");
    }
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
