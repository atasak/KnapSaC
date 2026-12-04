//! Tests of the rules of every command: the global options, the output and
//! the exit codes (see `doc/design/command-line-interface.md`).

use std::process::{Command, Output};

use knapsac::file_access::WARNING;
use knapsac::testing::TestDir;

/// Runs the program in `dir`, without `NO_COLOR`, `KNAPSAC_SAC2C` and `PATH`,
/// so that no `sac2c` can be found.
fn knapsac(dir: &TestDir, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_knapsac"));
    command
        .args(args)
        .current_dir(dir.path())
        .env("KNAPSAC_TEST_DIR", dir.path())
        .env_remove("NO_COLOR")
        .env_remove("KNAPSAC_SAC2C")
        .env_remove("PATH");
    command
}

fn run(command: &mut Command) -> Output {
    command.output().expect("the program starts")
}

/// Standard error without the warning of a build without `real-directories`.
fn stderr(output: &Output) -> String {
    let stderr = String::from_utf8(output.stderr.clone()).unwrap();
    stderr
        .strip_prefix(&format!("{WARNING}\n"))
        .unwrap_or_else(|| panic!("no warning first: {stderr}"))
        .to_string()
}

#[test]
fn version_prints_the_versions_of_knapsac_and_of_sac2c_s_options_on_standard_output() {
    let dir = TestDir::new();
    let output = run(&mut knapsac(&dir, &["--version"]));
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout.clone()).unwrap(),
        format!(
            "knapsac {} (options of sac2c {})\n",
            env!("CARGO_PKG_VERSION"),
            knapsac::sac2c::options::RELEASE
        )
    );
    assert_eq!(stderr(&output), "");
}

#[test]
fn a_command_that_does_not_call_sac2c_works_without_one() {
    let dir = TestDir::new();
    let missing = dir.join("sac2c");
    let missing = missing.to_str().unwrap();
    let output =
        run(knapsac(&dir, &["--sac2c", missing, "--version"]).env("KNAPSAC_SAC2C", missing));
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr(&output), "");
}

#[test]
fn without_a_command_the_help_goes_to_standard_error_with_code_2() {
    let dir = TestDir::new();
    for args in [&[][..], &["--quiet"], &["--color", "never", "--sac2c", "x"]] {
        let output = run(&mut knapsac(&dir, args));
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let help = stderr(&output);
        assert!(help.contains("Usage: knapsac"), "{args:?}: {help}");
    }
}

#[test]
fn an_unknown_option_or_command_exits_with_2() {
    let dir = TestDir::new();
    for args in [
        &["--no-such-option"][..],
        &["-v"],
        &["no-such-command"],
        &["--color", "sometimes"],
        &["--sac2c"],
    ] {
        let output = run(&mut knapsac(&dir, args));
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let stderr = stderr(&output);
        assert!(stderr.starts_with("error: "), "{args:?}: {stderr}");
    }
}

#[test]
fn quiet_with_verbose_is_an_error_with_code_2() {
    let dir = TestDir::new();
    let output = run(&mut knapsac(&dir, &["--quiet", "--verbose"]));
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = stderr(&output);
    assert!(
        stderr.starts_with("error: the argument '--quiet' cannot be used with '--verbose'"),
        "{stderr}"
    );
}

#[test]
fn an_error_exits_with_1() {
    let dir = TestDir::new();
    let output = run(knapsac(&dir, &["--version"]).env_remove("KNAPSAC_TEST_DIR"));
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(stderr(&output).starts_with("error: KNAPSAC_TEST_DIR is not set"));
}

#[test]
fn the_global_options_are_in_the_help() {
    let dir = TestDir::new();
    let output = run(&mut knapsac(&dir, &["--help"]));
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    for option in [
        "--quiet",
        "--verbose",
        "--color <WHEN>",
        "--sac2c <PATH>",
        "--help",
        "--version",
    ] {
        assert!(help.contains(option), "{option}: {help}");
    }
}
