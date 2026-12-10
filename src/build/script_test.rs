use std::collections::BTreeMap;
use std::ffi::OsString;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::build::BuildError;
use crate::build::script::{Script, TargetScript, check_output, run_in_target, script_command};
use crate::file_access::{self, FileAccessError};
use crate::manifest::configuration::{Configuration, PackagePath};
use crate::manifest::identifiers::PackageName;
use crate::resolution::modules::BuildPackage;
use crate::sac2c::Target;
use crate::testing::{TestDir, no_output};

fn words(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

/// The command line of a script with `contents`, with `sac2c -t seq` as the
/// command that compiles C.
fn command_of(contents: &str) -> (Vec<OsString>, PathBuf) {
    let dir = TestDir::new();
    let script = dir.file("build.sh", contents);
    let command = script_command(&script, &words(&["/bin/sac2c", "-t", "seq"])).unwrap();
    (command, script)
}

#[test]
fn a_script_without_a_hash_bang_line_runs_with_sh() {
    for contents in ["echo hi\n", "", "#!\necho hi\n", "#! \t\n"] {
        let (command, script) = command_of(contents);
        let script = script.to_str().unwrap();
        assert_eq!(
            command,
            words(&["sh", script, "/bin/sac2c", "-t", "seq"]),
            "{contents:?}"
        );
    }
}

#[test]
fn a_hash_bang_line_gives_the_program_and_at_most_one_argument() {
    let cases: [(&str, &[&str]); 4] = [
        ("#!/bin/bash\n", &["/bin/bash"]),
        ("#! /usr/bin/env python3\n", &["/usr/bin/env", "python3"]),
        ("#!/usr/bin/env -S a b \n", &["/usr/bin/env", "-S a b"]),
        ("#!/bin/sh -e", &["/bin/sh", "-e"]),
    ];
    for (contents, program) in cases {
        let (command, script) = command_of(contents);
        let mut expected = words(program);
        expected.extend(words(&[
            script.to_str().unwrap(),
            "/bin/sac2c",
            "-t",
            "seq",
        ]));
        assert_eq!(command, expected, "{contents:?}");
    }
}

/// The name of the package and the `build` of the checks of the output.
fn names() -> (PackageName, PackagePath) {
    (
        PackageName::new("fft").unwrap(),
        PackagePath::new("build.sh").unwrap(),
    )
}

/// An output directory in a new test directory.
fn output_dir() -> (TestDir, PathBuf) {
    let dir = TestDir::new();
    let out = dir.dir("out");
    (dir, out)
}

/// The problem and the details of the error of checking `out`.
fn output_error(out: &Path) -> (&'static str, Vec<String>) {
    let (package, build) = names();
    match check_output(out, &package, &build) {
        Err(BuildError::ScriptOutput {
            package,
            problem,
            details,
        }) => {
            assert_eq!(package.as_str(), "fft");
            assert_eq!(
                details[1],
                "build.sh must make only regular files, directories and links inside KNAPSAC_OUT_DIR."
            );
            (problem, details)
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn files_directories_and_links_inside_the_output_are_allowed() {
    let (_dir, out) = output_dir();
    file_access::create_dir_all(&out.join("lib/sub")).unwrap();
    file_access::write(&out.join("lib/libfftw.so.3"), "library").unwrap();
    symlink("libfftw.so.3", out.join("lib/libfftw.so")).unwrap();
    symlink("../../lib", out.join("lib/sub/up")).unwrap();
    symlink("lib", out.join("include")).unwrap();
    let (package, build) = names();
    check_output(&out, &package, &build).unwrap();
}

#[test]
fn an_absolute_link_leaves_the_output() {
    let (dir, out) = output_dir();
    file_access::create_dir(&out.join("lib")).unwrap();
    let target = dir.file("libfftw3.so", "library");
    symlink(&target, out.join("lib/libfftw.so")).unwrap();
    let (problem, details) = output_error(&out);
    assert_eq!(problem, "a symbolic link that leaves its output");
    assert_eq!(
        details[0],
        format!("lib/libfftw.so -> {}", target.display())
    );
}

#[test]
fn a_relative_link_that_leaves_the_output_is_an_error() {
    let (dir, out) = output_dir();
    dir.file("outside.h", "outside");
    symlink("../outside.h", out.join("fft.h")).unwrap();
    let (problem, details) = output_error(&out);
    assert_eq!(problem, "a symbolic link that leaves its output");
    assert_eq!(details[0], "fft.h -> ../outside.h");
}

#[test]
fn a_link_that_leaves_the_output_through_another_link_is_an_error() {
    let (dir, out) = output_dir();
    dir.file("outside.h", "outside");
    // Read without links, `here/../outside.h` would be `outside.h`.
    symlink(".", out.join("here")).unwrap();
    symlink("here/../outside.h", out.join("fft.h")).unwrap();
    let (problem, details) = output_error(&out);
    assert_eq!(problem, "a symbolic link that leaves its output");
    assert_eq!(details[0], "fft.h -> here/../outside.h");
}

#[test]
fn a_link_that_points_to_nothing_is_an_error() {
    let (_dir, out) = output_dir();
    symlink("missing.so", out.join("libfftw.so")).unwrap();
    let (problem, details) = output_error(&out);
    assert_eq!(problem, "a symbolic link that points to nothing");
    assert_eq!(details[0], "libfftw.so -> missing.so");
}

#[test]
fn a_loop_of_links_points_to_nothing() {
    let (_dir, out) = output_dir();
    symlink("b.h", out.join("a.h")).unwrap();
    symlink("a.h", out.join("b.h")).unwrap();
    let (problem, details) = output_error(&out);
    assert_eq!(problem, "a symbolic link that points to nothing");
    // The check of the path cannot follow the link, so its target is not read.
    assert_eq!(details[0], "a.h");
}

#[test]
fn a_fifo_in_the_output_is_an_error() {
    let (_dir, out) = output_dir();
    file_access::create_dir(&out.join("sub")).unwrap();
    let status = Command::new("mkfifo")
        .arg(out.join("sub/pipe"))
        .status()
        .unwrap();
    assert!(status.success());
    let (problem, details) = output_error(&out);
    assert_eq!(
        problem,
        "a file that is not a regular file, a directory or a symbolic link"
    );
    assert_eq!(details[0], "sub/pipe");
}

#[test]
fn a_package_outside_the_test_directory_is_refused_before_the_script_runs() {
    let dir = TestDir::new();
    let text = "[package]\nname = \"fft\"\nbuild = \"build.sh\"\n\n[library]\ndirs = \"src\"\n";
    let file = dir.file("KnapSaC.toml", text);
    let package = Configuration::parse(text, &file).unwrap().package.unwrap();
    let outside = BuildPackage {
        dir: PathBuf::from("/knapsac-outside-every-test-directory/fft"),
        package,
        modules: BTreeMap::new(),
    };
    let build = PackagePath::new("build.sh").unwrap();
    let target = Target::new("seq").unwrap();
    let build_dir = dir.dir("target").join("seq/default");
    let script = TargetScript {
        script: Script {
            package: &outside,
            build: &build,
            target: &target,
            compile_c: words(&["sac2c", "-t", "seq"]),
        },
        build_dir: &build_dir,
        fingerprint: String::new(),
        others: [0; 32],
    };
    let result = run_in_target(
        &script,
        &build_dir.join("work/1"),
        "fft (build.sh)",
        &no_output(),
    );
    match result {
        Err(BuildError::FileAccess(FileAccessError::Outside { path })) => {
            assert!(
                path.starts_with("/knapsac-outside-every-test-directory"),
                "{path:?}"
            );
        }
        other => panic!("{other:?}"),
    }
    // Neither a fingerprint nor the working directory is left.
    assert!(!file_access::exists(&build_dir.join("fingerprints")).unwrap());
    assert!(!file_access::exists(&build_dir.join("work/1")).unwrap());
}
