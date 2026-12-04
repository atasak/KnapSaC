//! The program `knapsac`: reads the command line, calls the library and prints
//! the results.

use std::error::Error as _;
use std::ffi::OsString;
use std::io::{IsTerminal, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{ArgGroup, Args, CommandFactory, Parser, Subcommand, ValueEnum};
use knapsac::commands::cache::Selection;
use knapsac::commands::init::{Ask, InitOptions, init};
use knapsac::manifest::identifiers::PackageName;
use knapsac::output::{ColorChoice, Output, Verbosity};

/// A package manager and build system for Single Assignment C (SaC).
#[derive(Parser)]
#[command(
    name = "knapsac",
    about,
    // `build.rs` gives the release of `sac2c` whose options KnapSaC knows.
    version = concat!(
        env!("CARGO_PKG_VERSION"),
        " (options of sac2c ",
        env!("KNAPSAC_SAC2C_RELEASE"),
        ")"
    ),
    arg_required_else_help = true
)]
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
enum Command {
    /// Make a directory into a new project
    Init(InitArgs),
    /// Choose versions again and change the lock file
    Update(UpdateArgs),
    /// Show or remove the entries of the central cache
    #[command(subcommand)]
    Cache(CacheCommand),
}

/// The commands of `knapsac cache` (see
/// `doc/design/command-line-interface.md`).
#[derive(Subcommand)]
enum CacheCommand {
    /// Show the entries of the central cache
    List(CacheListArgs),
    /// Remove entries from the central cache
    Clean(CacheCleanArgs),
}

/// The options of `knapsac cache list`.
#[derive(Args)]
struct CacheListArgs {
    /// Show only the entries that `knapsac cache clean --unused-days <N>`
    /// would remove
    #[arg(long, value_name = "N")]
    unused_days: Option<u64>,
}

/// The options of `knapsac cache clean`. One of `--unused-days` and `--all`
/// must be given.
#[derive(Args)]
#[command(group(ArgGroup::new("which").required(true).args(["unused_days", "all"])))]
struct CacheCleanArgs {
    /// Remove the source entries and build entries whose last use is more
    /// than N days ago
    #[arg(long, value_name = "N")]
    unused_days: Option<u64>,
    /// Remove every entry, including manifest entries, scan entries and the
    /// copy of the index
    #[arg(long)]
    all: bool,
    /// Show what would be removed, and remove nothing
    #[arg(long)]
    dry_run: bool,
}

/// The options of `knapsac init` (see `doc/design/configuration-file.md`).
#[derive(Args)]
struct InitArgs {
    /// The project's directory, created if it does not exist [default: the
    /// current directory]
    #[arg(long, value_name = "DIR")]
    path: Option<PathBuf>,
    /// The package's name [default: the base name of the project's directory]
    #[arg(long, value_name = "NAME")]
    name: Option<PackageName>,
    /// Create a library instead of an executable
    #[arg(long)]
    lib: bool,
    /// Do not run `git init`
    #[arg(long)]
    no_git: bool,
    /// Add the project to a directory that is not empty, without asking
    #[arg(long)]
    existing_project: bool,
}

/// The options of `knapsac update` (see
/// `doc/design/versions-and-lock-file.md`).
#[derive(Args)]
struct UpdateArgs {
    /// Choose only these packages again, and keep every other locked
    /// version [default: choose every version again]
    #[arg(value_name = "NAME")]
    names: Vec<PackageName>,
    /// Show the changes, but do not write the lock file
    #[arg(long)]
    dry_run: bool,
}

/// The test directory from `KNAPSAC_TEST_DIR`, resolved, without the feature
/// `real-directories`.
#[cfg(not(feature = "real-directories"))]
static TEST_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// The exit code of an error.
const ERROR: u8 = 1;
/// The exit code of a wrong command line, as `clap` gives it.
const USAGE: u8 = 2;

fn main() -> ExitCode {
    #[cfg(not(feature = "real-directories"))]
    {
        use knapsac::file_access::{self, FileAccessError};

        // Before anything else, so that it also comes before the help and
        // every error. The options are not read yet, so it has no colours.
        eprintln!("{}", file_access::WARNING);
        let added = match std::env::var_os("KNAPSAC_TEST_DIR") {
            Some(dir) => file_access::add_test_dir(Path::new(&dir)),
            None => Err(FileAccessError::NoTestDir),
        };
        match added {
            Ok(dir) => TEST_DIR.set(dir).expect("the test directory is set once"),
            Err(error) => {
                report(&Output::new(Verbosity::Normal, false), &error.into());
                return ExitCode::from(ERROR);
            }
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
    fn project() -> Result<PathBuf, knapsac::Error> {
        Ok(knapsac::project::find_project(&Self::current_dir()?)?)
    }

    /// The location of the central cache: `KNAPSAC_HOME`, or the default.
    /// Without the feature `real-directories`, the default is `cache` in the
    /// test directory.
    fn cache() -> Result<PathBuf, knapsac::Error> {
        #[cfg(not(feature = "real-directories"))]
        let default = TEST_DIR.get().map(|dir| dir.join("cache"));
        #[cfg(feature = "real-directories")]
        let default = knapsac::cache::default_location(
            std::env::var_os("XDG_CACHE_HOME").as_deref(),
            std::env::home_dir().as_deref(),
        );
        Ok(knapsac::cache::location(
            std::env::var_os("KNAPSAC_HOME").as_deref(),
            default,
        )?)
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
fn run(command: Command, context: &Context) -> Result<(), knapsac::Error> {
    match command {
        Command::Init(args) => {
            let current_dir = Context::current_dir()?;
            let options = InitOptions {
                dir: match args.path {
                    Some(path) => current_dir.join(path),
                    None => current_dir,
                },
                name: args.name,
                lib: args.lib,
                git: !args.no_git,
                existing_project: args.existing_project,
            };
            let mut ask = ask_on_terminal;
            let ask: Option<Ask<'_>> = std::io::stdin().is_terminal().then_some(&mut ask);
            init(&options, ask, &context.output)?;
            Ok(())
        }
        Command::Update(args) => {
            let project_dir = Context::project()?;
            let root = Context::cache()?;
            knapsac::commands::update::update(
                &project_dir,
                &args.names,
                args.dry_run,
                &root,
                &context.output,
            )?;
            Ok(())
        }
        Command::Cache(CacheCommand::List(args)) => {
            let root = Context::cache()?;
            let listing = knapsac::commands::cache::list(&root, args.unused_days, &context.output)?;
            print_result(&listing)
        }
        Command::Cache(CacheCommand::Clean(args)) => {
            let root = Context::cache()?;
            let selection = match args.unused_days {
                Some(days) => Selection::UnusedDays(days),
                None => Selection::All,
            };
            let listing =
                knapsac::commands::cache::clean(&root, selection, args.dry_run, &context.output)?;
            print_result(&listing)
        }
    }
}

/// Prints a result on standard output.
fn print_result(text: &str) -> Result<(), knapsac::Error> {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
        .map_err(|source| {
            knapsac::file_access::FileAccessError::Io {
                operation: "write to",
                path: PathBuf::from("standard output"),
                source,
            }
            .into()
        })
}

/// Asks on the terminal whether to add the project to a directory that is not
/// empty. Only `y` and `yes` mean yes, in any case.
fn ask_on_terminal(dir: &Path) -> std::io::Result<bool> {
    let mut stderr = std::io::stderr();
    write!(
        stderr,
        "`{}` is not empty. Add the project to it? [y/N] ",
        dir.display()
    )?;
    stderr.flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    let answer = answer.trim().to_ascii_lowercase();
    Ok(answer == "y" || answer == "yes")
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
