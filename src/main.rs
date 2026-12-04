//! The program `knapsac`: reads the command line, calls the library and prints
//! the results.

use std::error::Error as _;
use std::ffi::OsString;
use std::io::{IsTerminal, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{ArgAction, ArgGroup, Args, CommandFactory, Parser, Subcommand, ValueEnum};
use knapsac::commands::cache::Selection;
use knapsac::commands::init::{Ask, InitOptions, init};
use knapsac::manifest::identifiers::{ExecutableName, PackageName};
use knapsac::output::{ColorChoice, Output, Verbosity};
use knapsac::sac2c::command_line::{
    CommandKind, CommandLine, HelpRequest, OptionError, ProfileChoice,
};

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
    /// Build the project
    #[command(
        disable_help_flag = true,
        override_usage = "knapsac build [-t <name>]… [<sac2c option>…] [--profile <name>] [--debug] [--jobs <n>] [--locked]"
    )]
    Build(BuildArgs),
    /// Build one executable and run it
    #[command(
        disable_help_flag = true,
        override_usage = "knapsac run [<executable>] [-t <name>] [<sac2c option>…] [--profile <name>] [--debug] [--jobs <n>] [--locked] [-- <argument>…]"
    )]
    Run(RunArgs),
    /// Make one call of sac2c with any of its options
    #[command(
        disable_help_flag = true,
        override_usage = "knapsac debug [<unit>] [-t <name>] [<sac2c option>…] [--profile <name>] [--jobs <n>] [--locked] [--command-only]"
    )]
    Debug(DebugArgs),
    /// Remove the project's target/, except target/build.lock
    Clean,
    /// Show or remove the entries of the central cache
    #[command(subcommand)]
    Cache(CacheCommand),
}

/// The options of `knapsac build`, `run` and `debug` with two dashes (see
/// `doc/design/building-and-running.md`). The options of `sac2c` and `-t`
/// are taken out of the command line before `clap` reads it (see
/// [`prepare`]).
#[derive(Args)]
struct BuildOptions {
    /// The profile for the library and every executable; `default` means
    /// no profile
    #[arg(long, value_name = "NAME")]
    profile: Option<ProfileChoice>,
    /// Run up to N calls of sac2c at once [default: 1]
    #[arg(long, value_name = "N")]
    jobs: Option<std::num::NonZeroUsize>,
    /// Fail instead of changing the lock file
    #[arg(long)]
    locked: bool,
    /// KnapSaC's help, with the options of sac2c; `-h <page>` shows a page
    /// of sac2c's help
    #[arg(short = 'h', long = "help", action = ArgAction::Help)]
    help: Option<bool>,
}

/// The options of `knapsac build`.
#[derive(Args)]
struct BuildArgs {
    #[command(flatten)]
    options: BuildOptions,
    /// Allow sac2c's debug options, -d and -#
    #[arg(long)]
    debug: bool,
}

/// The options of `knapsac run`.
#[derive(Args)]
struct RunArgs {
    /// The executable to run [default: the project's only executable]
    #[arg(value_name = "EXECUTABLE")]
    executable: Option<ExecutableName>,
    #[command(flatten)]
    options: BuildOptions,
    /// Allow sac2c's debug options, -d and -#
    #[arg(long)]
    debug: bool,
    /// The arguments of the program
    #[arg(last = true, value_name = "ARGUMENT")]
    arguments: Vec<OsString>,
}

/// The options of `knapsac debug`.
#[derive(Args)]
#[expect(
    dead_code,
    reason = "15I8 builds what the unit uses and calls sac2c on it"
)]
struct DebugArgs {
    /// The module or executable: <package>/<Module>, exec/<name>, or a name
    /// of the project [default: the project's only executable]
    #[arg(value_name = "UNIT")]
    unit: Option<String>,
    #[command(flatten)]
    options: BuildOptions,
    /// Print the call of sac2c and its directory, without calling it
    #[arg(long)]
    command_only: bool,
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
    let prepared = prepare(std::env::args_os().collect());
    // `clap` exits with 2 for a wrong command line, and with 0 after the help
    // and the version.
    let cli = Cli::parse_from(prepared.args);
    let context = Context::new(cli.global);
    let Some(command) = cli.command else {
        // Only global options, such as `knapsac --quiet`.
        eprint!("{}", Cli::command().render_help());
        return ExitCode::from(USAGE);
    };
    if let Some((kind, line)) = prepared.sac2c {
        return match line {
            Ok(line) => run_with_sac2c(kind, command, &line, &context),
            Err(error) => {
                report(&context.output, &error.into());
                ExitCode::from(USAGE)
            }
        };
    }
    match run(command, &context) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report(&context.output, &error);
            ExitCode::from(ERROR)
        }
    }
}

/// The command line for `clap`, and for `knapsac build`, `run` and `debug`
/// the words that `clap` does not read.
struct Prepared {
    /// The words for `clap`.
    args: Vec<OsString>,
    /// The command, and its targets, options of `sac2c` and help, or the
    /// first error in them.
    sac2c: Option<(CommandKind, Result<CommandLine, OptionError>)>,
}

/// Takes the targets, the options of `sac2c` and the help out of the command
/// line of `knapsac build`, `run` and `debug`, so that `clap` only reads
/// KnapSaC's own options and arguments (see "The command line" in
/// `doc/design/sac2c-options.md`). Other command lines are left as they are.
fn prepare(args: Vec<OsString>) -> Prepared {
    let cli = Cli::command();
    // The command follows the global options and their values.
    let mut index = 1;
    while let Some(word) = args.get(index) {
        let Some(name) = word.to_str().and_then(|word| word.strip_prefix("--")) else {
            break;
        };
        match takes_value(&cli, name) {
            Some(true) => index += 2,
            Some(false) => index += 1,
            None => break,
        }
    }
    let kind = match args.get(index).and_then(|word| word.to_str()) {
        Some("build") => CommandKind::Build,
        Some("run") => CommandKind::Run,
        Some("debug") => CommandKind::Debug,
        _ => return Prepared { args, sac2c: None },
    };
    let subcommand = cli
        .find_subcommand(kind.name())
        .expect("the command is defined");
    let takes_value =
        |name: &str| takes_value(subcommand, name).or(takes_value(&cli, name)) == Some(true);
    // Without a current directory, a command that uses it stops with the
    // error of `Context::current_dir`.
    let current_dir = std::env::current_dir().unwrap_or_default();
    let line =
        knapsac::sac2c::command_line::split(&args[index + 1..], kind, &takes_value, &current_dir);
    let mut words = args[..=index].to_vec();
    if let Ok(line) = &line {
        words.extend(line.knapsac.iter().cloned());
    }
    Prepared {
        args: words,
        sac2c: Some((kind, line)),
    }
}

/// Whether the option `--<name>` of `command` takes a value, or `None` if
/// the command does not have it. A value joined with `=` is in the same word.
fn takes_value(command: &clap::Command, name: &str) -> Option<bool> {
    let (name, joined) = match name.split_once('=') {
        Some((name, _)) => (name, true),
        None => (name, false),
    };
    command
        .get_arguments()
        .find(|arg| arg.get_long() == Some(name))
        .map(|arg| !joined && arg.get_action().takes_values())
}

/// Runs `knapsac build`, `run` or `debug`, after the options of `sac2c` were
/// taken out of its command line: prints the help, or checks the class of
/// each option.
fn run_with_sac2c(
    kind: CommandKind,
    command: Command,
    line: &CommandLine,
    context: &Context,
) -> ExitCode {
    let debug = match &command {
        Command::Build(args) => args.debug,
        Command::Run(args) => args.debug,
        _ => false,
    };
    let result = match &line.help {
        Some(HelpRequest::Knapsac) => print_result(&help(kind)),
        Some(HelpRequest::Page(page)) => context.sac2c().and_then(|sac2c| {
            let sac2c = knapsac::sac2c::Sac2c::new(sac2c, std::env::var_os("SAC_TREE_PATH"));
            Ok(sac2c.help(page, &Context::current_dir()?, &context.output)?)
        }),
        None => {
            let checked = knapsac::sac2c::command_line::check(&line.options, kind, debug)
                .and_then(|()| knapsac::sac2c::command_line::check_targets(&line.targets, kind));
            let targets = match checked {
                Ok(targets) => targets,
                Err(error) => {
                    report(&context.output, &error.into());
                    return ExitCode::from(USAGE);
                }
            };
            let options = match &command {
                Command::Build(args) => {
                    return match build(targets, args, &line.options, context) {
                        Ok(()) => ExitCode::SUCCESS,
                        Err(error) => {
                            report(&context.output, &error);
                            ExitCode::from(ERROR)
                        }
                    };
                }
                Command::Run(args) => {
                    return match run_program(targets, args, &line.options, context) {
                        Ok(code) => ExitCode::from(code),
                        Err(error) => {
                            report(&context.output, &error);
                            ExitCode::from(ERROR)
                        }
                    };
                }
                Command::Debug(args) => &args.options,
                _ => unreachable!("`prepare` gives only these commands to `run_with_sac2c`"),
            };
            match prepare_build(targets, options, context) {
                Ok(()) => {
                    // A temporary end, until 15I8 makes `knapsac debug` do its
                    // work.
                    context.output.error(
                        format!(
                            "knapsac {} does not work yet: it comes in step 15I8",
                            kind.name()
                        ),
                        &[],
                    );
                    return ExitCode::from(ERROR);
                }
                Err(error) => Err(error),
            }
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report(&context.output, &error);
            ExitCode::from(ERROR)
        }
    }
}

/// `knapsac build` with the targets of the command line, `targets`, and the
/// options of `sac2c` on it, `options`, after their checks: reads the
/// settings, finds `sac2c` and the cache, and builds.
fn build(
    targets: Vec<knapsac::sac2c::Target>,
    args: &BuildArgs,
    options: &[knapsac::sac2c::command_line::GivenOption],
    context: &Context,
) -> Result<(), knapsac::Error> {
    let settings = Context::settings()?;
    let targets = knapsac::sac2c::command_line::choose_targets(targets, settings.target.as_ref());
    let project_dir = Context::project()?;
    let sac2c = knapsac::sac2c::Sac2c::new(context.sac2c()?, std::env::var_os("SAC_TREE_PATH"));
    let cache_root = Context::cache()?;
    let request = knapsac::commands::build::BuildRequest {
        project_dir: &project_dir,
        cache_root: &cache_root,
        sac2c: &sac2c,
        targets: &targets,
        profile: args.options.profile.as_ref(),
        options,
        debug: args.debug,
        jobs: settings.jobs(args.options.jobs),
        locked: args.options.locked,
    };
    knapsac::commands::build::build(&request, &context.output)?;
    Ok(())
}

/// `knapsac run` with the target of the command line, if any, in `targets`,
/// and the options of `sac2c` on it, `options`, after their checks: reads
/// the settings, finds the project, `sac2c` and the cache, builds and runs
/// the program. The result is KnapSaC's exit code, after the message for a
/// program killed by a signal.
fn run_program(
    targets: Vec<knapsac::sac2c::Target>,
    args: &RunArgs,
    options: &[knapsac::sac2c::command_line::GivenOption],
    context: &Context,
) -> Result<u8, knapsac::Error> {
    let settings = Context::settings()?;
    let targets = knapsac::sac2c::command_line::choose_targets(targets, settings.target.as_ref());
    let current_dir = Context::current_dir()?;
    let project_dir = Context::project()?;
    let sac2c = knapsac::sac2c::Sac2c::new(context.sac2c()?, std::env::var_os("SAC_TREE_PATH"));
    let cache_root = Context::cache()?;
    let request = knapsac::commands::run::RunRequest {
        build: knapsac::commands::build::BuildRequest {
            project_dir: &project_dir,
            cache_root: &cache_root,
            sac2c: &sac2c,
            targets: &targets,
            profile: args.options.profile.as_ref(),
            options,
            debug: args.debug,
            jobs: settings.jobs(args.options.jobs),
            locked: args.options.locked,
        },
        executable: args.executable.as_ref(),
        arguments: &args.arguments,
        current_dir: &current_dir,
    };
    let ran = knapsac::commands::run::run(&request, &context.output)?;
    let (code, message) = ran.exit();
    if let Some(message) = message {
        context.output.error(message, &[]);
    }
    Ok(code)
}

/// What `knapsac debug` does before it builds, so far: read the settings
/// and choose the targets, check the project's directory, find `sac2c`,
/// take the project lock, read the project and choose the library's
/// profile, and ask `sac2c -V` for its version, with the warning for another
/// release. The calls of `sac2c` run in `target/<target>/<profile>/work/1/`
/// of the first target. 15I8 continues from here.
fn prepare_build(
    targets: Vec<knapsac::sac2c::Target>,
    options: &BuildOptions,
    context: &Context,
) -> Result<(), knapsac::Error> {
    let settings = Context::settings()?;
    let targets = knapsac::sac2c::command_line::choose_targets(targets, settings.target.as_ref());
    let project_dir = Context::project()?;
    knapsac::build::check_project_dir(&project_dir)?;
    let sac2c = knapsac::sac2c::Sac2c::new(context.sac2c()?, std::env::var_os("SAC_TREE_PATH"));
    let _lock = knapsac::project::ProjectLock::take(&project_dir, &context.output)?;
    let package = knapsac::project::read_project(&project_dir)?;
    let profile =
        knapsac::sac2c::command_line::choose_profile(&package, options.profile.as_ref(), None)?;
    let profile = profile.map_or("default", |name| name.as_str());
    let work_dir = project_dir
        .join("target")
        .join(targets[0].as_str())
        .join(profile)
        .join("work/1");
    let version = sac2c.version(&work_dir)?;
    if let Some(warning) = knapsac::sac2c::command_line::release_warning(&version) {
        context.output.warning(warning, &[]);
    }
    Ok(())
}

/// The help of `knapsac build`, `run` or `debug`: KnapSaC's own options, and
/// then `-t` and the options of `sac2c` (see "Help" in
/// `doc/design/sac2c-options.md`).
fn help(kind: CommandKind) -> String {
    let mut cli = Cli::command();
    cli.build();
    let subcommand = cli
        .find_subcommand_mut(kind.name())
        .expect("the command is defined");
    format!(
        "{}\n{}",
        subcommand.render_help(),
        knapsac::sac2c::command_line::help(kind)
    )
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

    /// The settings, from the file of `KNAPSAC_SETTINGS`, or else the
    /// default file, or the defaults if there is no file. Without the
    /// feature `real-directories`, the default file is `settings.toml` in
    /// the test directory.
    fn settings() -> Result<knapsac::settings::Settings, knapsac::Error> {
        #[cfg(not(feature = "real-directories"))]
        let default = TEST_DIR.get().map(|dir| dir.join("settings.toml"));
        #[cfg(feature = "real-directories")]
        let default = knapsac::settings::default_location(
            std::env::var_os("XDG_CONFIG_HOME").as_deref(),
            std::env::home_dir().as_deref(),
        );
        let location =
            knapsac::settings::location(std::env::var_os("KNAPSAC_SETTINGS").as_deref(), default)?;
        match location {
            Some(path) => Ok(knapsac::settings::Settings::read(&path)?),
            None => Ok(knapsac::settings::Settings::default()),
        }
    }

    /// The `sac2c` to use, only for a command that calls it.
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
        Command::Clean => {
            let project_dir = Context::project()?;
            knapsac::commands::clean::clean(&project_dir, &context.output)?;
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
        Command::Build(_) | Command::Run(_) | Command::Debug(_) => {
            unreachable!("`prepare` gives these commands to `run_with_sac2c`")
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
    let mut lines = error.details();
    let mut cause = error.source();
    while let Some(error) = cause {
        lines.push(error.to_string());
        cause = error.source();
    }
    lines
}

#[cfg(test)]
mod main_test;
