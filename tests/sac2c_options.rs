//! Tests of the options of `sac2c` on the command line of `knapsac build`,
//! `run` and `debug`, and of their help (see
//! `doc/design/sac2c-options.md`).

use std::process::{Command, Output};

use knapsac::file_access::WARNING;
use knapsac::sac2c::options::RELEASE;
use knapsac::testing::TestDir;

const COMMANDS: [&str; 3] = ["build", "run", "debug"];

/// Runs the program in `dir`, without `NO_COLOR`, `KNAPSAC_SAC2C` and
/// `SAC_TREE_PATH`.
fn knapsac(dir: &TestDir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_knapsac"))
        .args(args)
        .current_dir(dir.path())
        .env("KNAPSAC_TEST_DIR", dir.path())
        .env_remove("NO_COLOR")
        .env_remove("KNAPSAC_SAC2C")
        .env_remove("SAC_TREE_PATH")
        .output()
        .expect("the program starts")
}

/// Standard error without the warning of a build without `real-directories`.
fn stderr(output: &Output) -> String {
    let stderr = String::from_utf8(output.stderr.clone()).unwrap();
    stderr
        .strip_prefix(&format!("{WARNING}\n"))
        .unwrap_or_else(|| panic!("no warning first: {stderr}"))
        .to_string()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn install_is_refused_by_every_command() {
    let dir = TestDir::new();
    for command in COMMANDS {
        let output = knapsac(&dir, &[command, "-O3", "-install"]);
        assert_eq!(output.status.code(), Some(2), "{command}");
        assert_eq!(
            stderr(&output),
            "error: -install writes into sac2c's installation, so KnapSaC never passes it\n",
            "{command}"
        );
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn an_unknown_option_is_a_wrong_command_line() {
    let dir = TestDir::new();
    let output = knapsac(&dir, &["run", "-fast"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr(&output),
        format!(
            "error: unknown option of sac2c: -fast\n  KnapSaC knows the options of sac2c {RELEASE}. See `knapsac run -h`.\n"
        )
    );
}

#[test]
fn a_refused_class_is_a_wrong_command_line_with_its_message() {
    let dir = TestDir::new();
    let output = knapsac(&dir, &["build", "-b", "3"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr(&output),
        "error: -b stops the build, so knapsac build does not accept it\n  To debug sac2c, use `knapsac debug <unit> -b …`.\n"
    );
    let output = knapsac(&dir, &["debug", "-I", "include"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr(&output),
        "error: -I has no effect in sac2c\n  For the preprocessor's include path, use -cppI.\n"
    );
}

#[test]
fn the_debug_option_allows_d_and_hash() {
    let dir = TestDir::new();
    let output = knapsac(&dir, &["build", "-d", "nocleanup"]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("accepts it only with --debug"));
    // A project and a `sac2c`, so that the commands get past the checks.
    dir.file(
        "KnapSaC.toml",
        "[package]\nname = \"matrix\"\n\n[library]\ndirs = \"src\"\n\n[[executable]]\nname = \"bench\"\nmain = \"bench.sac\"\n",
    );
    let src = dir.dir("src");
    knapsac::file_access::write(&src.join("Matrix.sac"), "module Matrix;\n").unwrap();
    dir.file("bench.sac", "use Matrix: all;\n");
    let sac2c = dir.sac2c(&[
        ("TREE_OUTPUTDIR", ""),
        ("TREEPATH", ""),
        ("TARGET_ENV", "host"),
        ("SBI", "seq"),
        ("VARIANT", ""),
        ("TREE_DLLEXT", ".so"),
    ]);
    dir.file("sac2c-version", &format!("sac2c {RELEASE}\n"));
    dir.file("sac2c-prsc", "CC: gcc\n");
    let mut args = vec!["build", "-d", "nocleanup", "--debug", "-#", "d,x"];
    args.extend(["--sac2c", sac2c.to_str().unwrap()]);
    let output = knapsac(&dir, &args);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let output = knapsac(
        &dir,
        &[
            "run",
            "--debug",
            "-d",
            "nocleanup",
            "--sac2c",
            sac2c.to_str().unwrap(),
        ],
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let mut args = vec!["debug", "-d", "nocleanup", "-b", "3"];
    args.extend(["--sac2c", sac2c.to_str().unwrap()]);
    let output = knapsac(&dir, &args);
    // `knapsac debug` passes them, without `--debug`.
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let calls = knapsac::file_access::read_to_string(&dir.join("sac2c-calls.log")).unwrap();
    let last = calls.lines().last().unwrap();
    assert!(last.contains(" -d nocleanup -b 3 -o "), "{last}");
}

#[test]
fn global_options_may_follow_the_command() {
    let dir = TestDir::new();
    // `--quiet` and `--verbose` together are an error of `clap`, so both
    // reach it, also around options of `sac2c`.
    let output = knapsac(
        &dir,
        &["build", "--quiet", "-O3", "--color", "never", "--verbose"],
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("--verbose"), "{}", stderr(&output));
    // The value of `--color` is not the command's argument.
    let output = knapsac(&dir, &["build", "--color", "always", "-install"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("\x1b["), "{}", stderr(&output));
}

#[test]
fn knapsac_s_own_options_are_still_checked() {
    let dir = TestDir::new();
    for args in [
        &["build", "bench"][..],
        &["build", "--profile", "Fast"],
        &["build", "--jobs", "0"],
        &["build", "--", "x"],
        &["debug", "--debug"],
        &["build", "--unknown"],
    ] {
        let output = knapsac(&dir, args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn h_prints_knapsac_s_help_with_the_options_of_sac2c() {
    let dir = TestDir::new();
    for command in COMMANDS {
        for option in ["-h", "-help", "--help"] {
            let output = knapsac(&dir, &[command, "-O3", option]);
            assert_eq!(output.status.code(), Some(0), "{command} {option}");
            assert_eq!(stderr(&output), "", "{command} {option}");
            let help = stdout(&output);
            assert!(
                help.contains(&format!("Usage: knapsac {command}")),
                "{help}"
            );
            assert!(help.contains("--profile <NAME>"), "{help}");
            assert!(help.contains("-t <name>, -target <name>"), "{help}");
            assert!(
                help.contains(&format!("Options of sac2c {RELEASE}")),
                "{help}"
            );
            assert!(help.contains("-install"), "{help}");
            assert!(help.contains("-cti-no-color"), "{help}");
        }
    }
    let help = stdout(&knapsac(&dir, &["debug", "-h"]));
    assert!(help.contains("--command-only"), "{help}");
    assert!(!help.contains("--debug "), "{help}");
    let help = stdout(&knapsac(&dir, &["build", "-h"]));
    assert!(help.contains("--debug"), "{help}");
}

#[test]
fn h_with_a_page_runs_sac2c_s_help() {
    let dir = TestDir::new();
    let sac2c = dir.program(
        "sac2c",
        "#!/bin/sh\necho \"page of sac2c: $*\"\necho \"in $(pwd)\" >&2\n",
    );
    let sac2c = sac2c.to_str().unwrap();
    for (args, page) in [
        (&["build", "-h", "opt"][..], "opt"),
        (&["build", "-hmt"], "mt"),
        (&["debug", "-help", "all"], "all"),
        // `bench` is a page, not the executable.
        (&["run", "-h", "bench"], "bench"),
    ] {
        let mut args = args.to_vec();
        args.extend(["--sac2c", sac2c]);
        let output = knapsac(&dir, &args);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            stderr(&output)
        );
        assert_eq!(stdout(&output), format!("page of sac2c: -h {page}\n"));
        assert_eq!(stderr(&output), format!("in {}\n", dir.path().display()));
    }
}

#[test]
fn a_failed_help_page_is_an_error() {
    let dir = TestDir::new();
    let sac2c = dir.program("sac2c", "#!/bin/sh\necho 'no such page' >&2\nexit 3\n");
    let output = knapsac(
        &dir,
        &["build", "-h", "x", "--sac2c", sac2c.to_str().unwrap()],
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "no such page\nerror: `sac2c -h x` failed (exit status: 3)\n"
    );
}

#[test]
fn h_with_a_page_needs_sac2c() {
    let dir = TestDir::new();
    let missing = dir.join("sac2c");
    let output = knapsac(
        &dir,
        &["build", "-h", "opt", "--sac2c", missing.to_str().unwrap()],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).starts_with("error: sac2c not found"),
        "{}",
        stderr(&output)
    );
}
