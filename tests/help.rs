//! Tests of the program's help.
//!
//! These run the program without `KNAPSAC_TEST_DIR`, because it does not use
//! any files yet. 3I7 runs them with `KNAPSAC_TEST_DIR` set to a `TestDir`.

use std::process::{Command, Output};

fn knapsac(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_knapsac"))
        .args(args)
        .output()
        .expect("the program starts")
}

#[test]
fn help_goes_to_standard_output() {
    for option in ["-h", "--help"] {
        let output = knapsac(&[option]);
        assert_eq!(output.status.code(), Some(0), "{option}");
        let help = String::from_utf8(output.stdout).unwrap();
        assert!(help.contains("Usage: knapsac"), "{option}: {help}");
        assert!(output.stderr.is_empty(), "{option}");
    }
}

#[test]
fn without_a_command_the_help_goes_to_standard_error() {
    let output = knapsac(&[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let help = String::from_utf8(output.stderr).unwrap();
    assert!(help.contains("Usage: knapsac"), "{help}");
}
