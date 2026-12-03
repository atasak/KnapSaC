//! The program `knapsac`: reads the command line, calls the library and prints
//! the results.

use std::error::Error as _;
use std::ffi::OsString;
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use knapsac::output::{ColorChoice, Output, Verbosity};

/// A package manager and build system for Single Assignment C (SaC).
#[derive(Parser)]
#[command(name = "knapsac", about, version, arg_required_else_help = true)]
struct Cli {
    #[command(flatten)]
    global: GlobalOptions,
    #[command(subcommand)]
    command: Option<Command>,
}

/// The options that every command accepts (see
/// `doc/design/command-line-interface.md`).
#[derive(Args)]
struct GlobalOptions {
    /// Print no status lines, only warnings and errors
    #[arg(long, global = true, conflicts_with = "verbose")]
    quiet: bool,
    /// Also print every call of `git` and `sac2c`
    #[arg(long, global = true)]
    verbose: bool,
    /// Whether messages are coloured
    #[arg(long, global = true, value_name = "WHEN", default_value = "auto")]
    color: Color,
    /// The `sac2c` to use
    #[arg(long, global = true, value_name = "PATH")]
    sac2c: Option<OsString>,
}

/// The values of `--color`.
#[derive(Clone, Copy, ValueEnum)]
enum Color {
    Auto,
    Always,
    Never,
}

/// The commands. Each one comes in its own step of the implementation plan.
#[derive(Subcommand)]
enum Command {}

/// The exit code of an error.
const ERROR: u8 = 1;
/// The exit code of a wrong command line, as `clap` gives it.
const USAGE: u8 = 2;

fn main() -> ExitCode {
    #[cfg(not(feature = "real-directories"))]
    {
        use knapsac::file_access::{self, FileAccessError};
        use std::path::Path;

        // Before anything else, so that it also comes before the help and
        // every error. The options are not read yet, so it has no colours.
        eprintln!("{}", file_access::WARNING);
        let added = match std::env::var_os("KNAPSAC_TEST_DIR") {
            Some(dir) => file_access::add_test_dir(Path::new(&dir)).map(drop),
            None => Err(FileAccessError::NoTestDir),
        };
        if let Err(error) = added {
            report(&Output::new(Verbosity::Normal, false), &error.into());
            return ExitCode::from(ERROR);
        }
    }
    // `clap` exits with 2 for a wrong command line, and with 0 after the help
    // and the version.
    let cli = Cli::parse();
    let context = Context::new(cli.global);
    let Some(command) = cli.command else {
        // Only global options, such as `knapsac --quiet`.
        eprint!("{}", Cli::command().render_help());
        return ExitCode::from(USAGE);
    };
    match run(command, &context) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report(&context.output, &error);
            ExitCode::from(ERROR)
        }
    }
}

/// What every command gets from the global options and the environment.
struct Context {
    output: Output,
    sac2c: Option<OsString>,
}

impl Context {
    fn new(options: GlobalOptions) -> Self {
        let verbosity = match (options.quiet, options.verbose) {
            (true, _) => Verbosity::Quiet,
            (false, true) => Verbosity::Verbose,
            (false, false) => Verbosity::Normal,
        };
        let color = match options.color {
            Color::Auto => ColorChoice::Auto,
            Color::Always => ColorChoice::Always,
            Color::Never => ColorChoice::Never,
        };
        let color = color.colors(
            std::io::stderr().is_terminal(),
            std::env::var_os("NO_COLOR").is_some(),
        );
        Context {
            output: Output::new(verbosity, color),
            sac2c: options.sac2c,
        }
    }

    /// The directory that the program runs in.
    #[expect(
        dead_code,
        reason = "the commands that use it come in their own steps, from 12I3 on"
    )]
    fn current_dir() -> Result<PathBuf, knapsac::Error> {
        std::env::current_dir().map_err(|source| {
            knapsac::file_access::FileAccessError::Io {
                operation: "find the current directory",
                path: PathBuf::from("."),
                source,
            }
            .into()
        })
    }

    /// The project that a command works on.
    #[expect(
        dead_code,
        reason = "`update`, `build`, `run`, `debug` and `clean` use it, which come in phases 14 and 15"
    )]
    fn project(&self) -> Result<PathBuf, knapsac::Error> {
        Ok(knapsac::project::find_project(&Self::current_dir()?)?)
    }

    /// The `sac2c` to use, only for a command that calls it.
    #[expect(
        dead_code,
        reason = "`build`, `run` and `debug` use it, which come in phase 15"
    )]
    fn sac2c(&self) -> Result<PathBuf, knapsac::Error> {
        let variable = std::env::var_os("KNAPSAC_SAC2C");
        let search_path = std::env::var_os("PATH").unwrap_or_default();
        Ok(knapsac::sac2c::find_sac2c(
            self.sac2c.as_deref(),
            variable.as_deref(),
            &search_path,
            &Self::current_dir()?,
        )?)
    }
}

/// Runs a command.
#[expect(
    unused_variables,
    reason = "there are no commands yet; the first one comes in 12I3"
)]
fn run(command: Command, context: &Context) -> Result<(), knapsac::Error> {
    match command {}
}

/// Prints an error in the form of the design: the `error:` line, followed by
/// its details and its causes, indented.
fn report(output: &Output, error: &knapsac::Error) {
    let lines = error_lines(error);
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    output.error(error, &lines);
}

/// The lines below an error's `error:` line: its details, and then its causes.
fn error_lines(error: &knapsac::Error) -> Vec<String> {
    let mut lines: Vec<String> = error.details().into_iter().map(String::from).collect();
    let mut cause = error.source();
    while let Some(error) = cause {
        lines.push(error.to_string());
        cause = error.source();
    }
    lines
}

#[cfg(test)]
mod main_test;
