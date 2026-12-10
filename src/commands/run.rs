//! `knapsac run` (see "`knapsac run`" in
//! `doc/design/building-and-running.md`), which builds one executable, with
//! only what it needs, and runs it.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use super::build::{BuildRequest, Built, Program, Roots, build_units};
use crate::cache::Use;
use crate::manifest::configuration::{Executable, Package};
use crate::manifest::identifiers::ExecutableName;
use crate::output::Output;

/// An error of `knapsac run`.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// The project has no executable.
    #[error("the project has no executable to run")]
    NoExecutable,
    /// No executable is named, and the project has several.
    #[error("the project has several executables, so `knapsac run` needs the name of one")]
    SeveralExecutables {
        /// The line that lists their names.
        details: Vec<String>,
    },
    /// The project has no executable with the given name.
    #[error("the project has no executable `{name}`")]
    UnknownExecutable {
        /// The name.
        name: ExecutableName,
        /// The line that lists the names of its executables.
        details: Vec<String>,
    },
    /// The program cannot be started.
    #[error("cannot run `{}`", program.display())]
    Start {
        /// The program.
        program: PathBuf,
        /// The error of starting it.
        #[source]
        source: io::Error,
    },
    /// KnapSaC cannot keep running on Ctrl-C while the program runs.
    #[error("cannot set what Ctrl-C does while the program runs")]
    CtrlC(#[source] io::Error),
}

impl RunError {
    /// The lines that the program prints below the `error:` line: the names
    /// of the executables, when the name is missing or unknown.
    pub fn details(&self) -> Vec<&str> {
        match self {
            RunError::SeveralExecutables { details }
            | RunError::UnknownExecutable { details, .. } => {
                details.iter().map(String::as_str).collect()
            }
            RunError::NoExecutable | RunError::Start { .. } | RunError::CtrlC(_) => Vec::new(),
        }
    }
}

/// The executable of `project` that `knapsac run` runs: the one called
/// `name`, or the only one if no name is given.
///
/// ```
/// use std::path::Path;
/// use knapsac::commands::run::choose_executable;
/// use knapsac::manifest::configuration::Configuration;
///
/// let text = "[package]\nname = \"matrix\"\n\n[[executable]]\nname = \"bench\"\nmain = \"src/bench.sac\"\n";
/// let package = Configuration::parse(text, Path::new("KnapSaC.toml")).unwrap().package.unwrap();
/// assert_eq!(choose_executable(&package, None).unwrap().name.as_str(), "bench");
/// assert!(choose_executable(&package, Some(&"solve".parse().unwrap())).is_err());
/// ```
pub fn choose_executable<'a>(
    project: &'a Package,
    name: Option<&ExecutableName>,
) -> Result<&'a Executable, RunError> {
    let names = || {
        let names: Vec<&str> = project
            .executables
            .iter()
            .map(|executable| executable.name.as_str())
            .collect();
        if names.is_empty() {
            vec!["The project has no executables.".to_string()]
        } else {
            vec![format!("Its executables are: {}", names.join(", "))]
        }
    };
    match name {
        Some(name) => project
            .executables
            .iter()
            .find(|executable| &executable.name == name)
            .ok_or_else(|| RunError::UnknownExecutable {
                name: name.clone(),
                details: names(),
            }),
        None => match project.executables.as_slice() {
            [] => Err(RunError::NoExecutable),
            [only] => Ok(only),
            _ => Err(RunError::SeveralExecutables { details: names() }),
        },
    }
}

/// What `knapsac run` is given, besides what `knapsac build` is given.
#[derive(Debug, Clone, Copy)]
pub struct RunRequest<'a> {
    /// What the build is given. `build.targets` holds one target.
    pub build: BuildRequest<'a>,
    /// The executable, if it is named.
    pub executable: Option<&'a ExecutableName>,
    /// The arguments of the program, after `--`.
    pub arguments: &'a [OsString],
    /// The directory that the program runs in: the current directory.
    pub current_dir: &'a Path,
}

/// How the program of `knapsac run` ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    /// The executable.
    pub name: ExecutableName,
    /// How it ended.
    pub status: ExitStatus,
}

impl Ran {
    /// KnapSaC's exit code: the program's exit code, or `128 + n` for a
    /// program killed by the signal `n`, with the message for it (see "Exit
    /// codes" in `doc/design/command-line-interface.md`). For `SIGINT`,
    /// which Ctrl-C sends to KnapSaC and the program, there is no message.
    pub fn exit(&self) -> (u8, Option<String>) {
        exit_code(self.name.as_str(), self.status)
    }
}

/// KnapSaC's exit code after the program `name` ended with `status`, as
/// [`Ran::exit`] describes, for `knapsac run` and for the call of `sac2c` of
/// `knapsac debug`.
pub fn exit_code(name: &str, status: ExitStatus) -> (u8, Option<String>) {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;

        if let Some(signal) = status.signal() {
            let code = u8::try_from(128 + signal).unwrap_or(u8::MAX);
            if signal == libc::SIGINT {
                return (code, None);
            }
            let message = match signal_name(signal) {
                Some(signal_name) => {
                    format!("{name} was killed by signal {signal} ({signal_name})")
                }
                None => format!("{name} was killed by signal {signal}"),
            };
            return (code, Some(message));
        }
    }
    let code = status.code().unwrap_or(1);
    (u8::try_from(code & 0xff).unwrap_or(1), None)
}

/// `knapsac run`: builds the project's library and the executable, as
/// [`build`](super::build::build) does with only this executable, records
/// the use of the build entries that the program uses, and of the script
/// entries of the packages of the modules that it uses, in their `.ran`,
/// releases `cache.lock` and the project lock, and then runs the program in
/// `request.current_dir` with `request.arguments`, and the same standard
/// input, output and error. While the program runs, Ctrl-C does not stop
/// KnapSaC, which waits for the program.
pub fn run(request: &RunRequest<'_>, output: &Output) -> Result<Ran, crate::Error> {
    let Built {
        program,
        cache,
        project_lock,
        ..
    } = build_units(&request.build, Roots::One(request.executable), output)?;
    let Program {
        name,
        path,
        entries,
    } = program.expect("a build of one executable gives its program");
    for entry in &entries {
        cache.record_use(entry, Use::Ran)?;
    }
    drop(cache);
    drop(project_lock);
    keep_running_on_ctrl_c().map_err(RunError::CtrlC)?;
    let status = Command::new(&path)
        .args(request.arguments)
        .current_dir(request.current_dir)
        .status()
        .map_err(|source| RunError::Start {
            program: path,
            source,
        })?;
    Ok(Ran { name, status })
}

/// Makes Ctrl-C not stop KnapSaC, but leaves it to stop the program, which
/// gets `SIGINT` too. The handler does nothing; unlike ignoring the signal,
/// a handler is not passed on to the program.
#[cfg(unix)]
pub(super) fn keep_running_on_ctrl_c() -> io::Result<()> {
    extern "C" fn nothing(_: libc::c_int) {}

    // SAFETY: `action` is fully initialized: zeroed, with an empty mask and
    // a handler that does nothing, which is safe in a signal handler.
    let result = unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = nothing as extern "C" fn(libc::c_int) as libc::sighandler_t;
        action.sa_flags = libc::SA_RESTART;
        libc::sigemptyset(&raw mut action.sa_mask);
        libc::sigaction(libc::SIGINT, &raw const action, std::ptr::null_mut())
    };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(unix))]
pub(super) fn keep_running_on_ctrl_c() -> io::Result<()> {
    Ok(())
}

/// The name of the signal `n`, such as `SIGSEGV`, for the usual signals.
#[cfg(unix)]
pub(crate) fn signal_name(n: libc::c_int) -> Option<&'static str> {
    let names = [
        (libc::SIGHUP, "SIGHUP"),
        (libc::SIGINT, "SIGINT"),
        (libc::SIGQUIT, "SIGQUIT"),
        (libc::SIGILL, "SIGILL"),
        (libc::SIGTRAP, "SIGTRAP"),
        (libc::SIGABRT, "SIGABRT"),
        (libc::SIGBUS, "SIGBUS"),
        (libc::SIGFPE, "SIGFPE"),
        (libc::SIGKILL, "SIGKILL"),
        (libc::SIGUSR1, "SIGUSR1"),
        (libc::SIGSEGV, "SIGSEGV"),
        (libc::SIGUSR2, "SIGUSR2"),
        (libc::SIGPIPE, "SIGPIPE"),
        (libc::SIGALRM, "SIGALRM"),
        (libc::SIGTERM, "SIGTERM"),
        (libc::SIGCHLD, "SIGCHLD"),
        (libc::SIGCONT, "SIGCONT"),
        (libc::SIGSTOP, "SIGSTOP"),
        (libc::SIGTSTP, "SIGTSTP"),
        (libc::SIGTTIN, "SIGTTIN"),
        (libc::SIGTTOU, "SIGTTOU"),
        (libc::SIGURG, "SIGURG"),
        (libc::SIGXCPU, "SIGXCPU"),
        (libc::SIGXFSZ, "SIGXFSZ"),
        (libc::SIGVTALRM, "SIGVTALRM"),
        (libc::SIGPROF, "SIGPROF"),
        (libc::SIGWINCH, "SIGWINCH"),
        (libc::SIGIO, "SIGIO"),
        (libc::SIGSYS, "SIGSYS"),
    ];
    names
        .iter()
        .find(|(number, _)| *number == n)
        .map(|(_, name)| *name)
}
