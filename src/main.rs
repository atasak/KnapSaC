//! The program `knapsac`: reads the command line, calls the library and prints
//! the results.

use std::error::Error as _;
use std::process::ExitCode;

use clap::Parser;

/// A package manager and build system for Single Assignment C (SaC).
#[derive(Parser)]
#[command(name = "knapsac", about, arg_required_else_help = true)]
struct Cli {}

fn main() -> ExitCode {
    #[cfg(not(feature = "real-directories"))]
    {
        use knapsac::file_access::{self, FileAccessError};
        use std::path::Path;

        // Before anything else, so that it also comes before the help and
        // every error.
        eprintln!("{}", file_access::WARNING);
        let added = match std::env::var_os("KNAPSAC_TEST_DIR") {
            Some(dir) => file_access::add_test_dir(Path::new(&dir)).map(drop),
            None => Err(FileAccessError::NoTestDir),
        };
        if let Err(error) = added {
            report(&error.into());
            return ExitCode::FAILURE;
        }
    }
    Cli::parse();
    ExitCode::SUCCESS
}

/// Prints an error in the form of the design.
#[cfg_attr(
    feature = "real-directories",
    expect(
        dead_code,
        reason = "only the check of KNAPSAC_TEST_DIR reports errors yet"
    )
)]
fn report(error: &knapsac::Error) {
    eprint!("{}", error_text(error));
}

/// An error in the form of the design: the `error:` line, followed by its
/// details and its causes, indented.
#[cfg_attr(
    feature = "real-directories",
    expect(
        dead_code,
        reason = "only the check of KNAPSAC_TEST_DIR reports errors yet"
    )
)]
fn error_text(error: &knapsac::Error) -> String {
    let mut text = format!("error: {error}\n");
    for line in error.details() {
        text += &format!("  {line}\n");
    }
    let mut cause = error.source();
    while let Some(error) = cause {
        text += &format!("  {error}\n");
        cause = error.source();
    }
    text
}

#[cfg(test)]
mod main_test;
