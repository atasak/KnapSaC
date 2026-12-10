//! Tests of the program's help.

use std::process::{Command, Output};

use knapsac::file_access::WARNING;
use knapsac::testing::TestDir;

fn knapsac(dir: &TestDir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_knapsac"))
        .args(args)
        .current_dir(dir.path())
        .env("KNAPSAC_TEST_DIR", dir.path())
        .output()
        .expect("the program starts")
}

#[test]
fn help_goes_to_standard_output() {
    let dir = TestDir::new();
    for option in ["-h", "--help"] {
        let output = knapsac(&dir, &[option]);
        assert_eq!(output.status.code(), Some(0), "{option}");
        let help = String::from_utf8(output.stdout).unwrap();
        assert!(help.contains("Usage: knapsac"), "{option}: {help}");
        // Only the warning of a build without `real-directories`.
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            format!("{WARNING}\n"),
            "{option}"
        );
    }
}

#[test]
fn unused_days_of_cache_clean_names_every_kind_of_entry_that_it_removes() {
    let dir = TestDir::new();
    let output = knapsac(&dir, &["cache", "clean", "--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    // `clap` joins the lines of the doc comment.
    assert!(
        help.contains("Remove the source entries, build entries and script entries whose last use is more than N days ago"),
        "{help}"
    );
}

#[test]
fn there_is_no_help_command() {
    let dir = TestDir::new();
    for args in [&["help", "build"][..], &["cache", "help", "list"]] {
        let output = knapsac(&dir, args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.contains("error: unrecognized subcommand 'help'"),
            "{args:?}: {stderr}"
        );
    }
}

#[test]
fn without_a_command_the_help_goes_to_standard_error() {
    let dir = TestDir::new();
    let output = knapsac(&dir, &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let help = String::from_utf8(output.stderr).unwrap();
    let help = help
        .strip_prefix(&format!("{WARNING}\n"))
        .unwrap_or_else(|| panic!("no warning first: {help}"));
    assert!(help.contains("Usage: knapsac"), "{help}");
}
