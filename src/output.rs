//! KnapSaC's messages on standard error: status lines, warnings and errors (see
//! `doc/design/command-line-interface.md`).
//!
//! The program makes one [`Output`] from the global options, and the library
//! prints through it. Standard output is only for results, which do not go
//! through this module.

use std::ffi::OsStr;
use std::fmt::Display;
use std::io::{self, Write};
use std::process::Command;
use std::sync::{Mutex, PoisonError};

/// How much KnapSaC prints: `--quiet`, the default, or `--verbose`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verbosity {
    /// No status lines, only warnings and errors.
    Quiet,
    /// Status lines, warnings and errors.
    Normal,
    /// Also every call of `git` and `sac2c`, as `Running <command line>`.
    Verbose,
}

/// The value of `--color`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorChoice {
    /// Colours when standard error is a terminal and `NO_COLOR` is not set.
    Auto,
    /// Always colours.
    Always,
    /// Never colours.
    Never,
}

impl ColorChoice {
    /// Whether messages are coloured, given whether standard error is a
    /// terminal and whether `NO_COLOR` is set. `NO_COLOR` only matters for
    /// [`ColorChoice::Auto`].
    pub fn colors(self, is_terminal: bool, no_color: bool) -> bool {
        match self {
            ColorChoice::Auto => is_terminal && !no_color,
            ColorChoice::Always => true,
            ColorChoice::Never => false,
        }
    }
}

const GREEN: &str = "\x1b[1;32m";
const YELLOW: &str = "\x1b[1;33m";
const RED: &str = "\x1b[1;31m";
const RESET: &str = "\x1b[0m";

/// Where KnapSaC's messages go, and how they look.
///
/// Its methods take `&self`, so that work that runs at the same time can share
/// it. Each message is written at once, so the lines of two messages are not
/// mixed. A message that cannot be written is left out.
pub struct Output {
    verbosity: Verbosity,
    color: bool,
    stream: Mutex<Box<dyn Write + Send>>,
}

impl Output {
    /// Messages on standard error.
    pub fn new(verbosity: Verbosity, color: bool) -> Self {
        Self::to_writer(verbosity, color, Box::new(io::stderr()))
    }

    /// Messages on another stream, such as a buffer in a test.
    pub fn to_writer(verbosity: Verbosity, color: bool, stream: Box<dyn Write + Send>) -> Self {
        Output {
            verbosity,
            color,
            stream: Mutex::new(stream),
        }
    }

    /// How much is printed.
    pub fn verbosity(&self) -> Verbosity {
        self.verbosity
    }

    /// A status line, such as `Compiling fft 0.3.1`: the verb, green and bold
    /// with colours, and the rest. `--quiet` leaves it out.
    pub fn status(&self, verb: &str, rest: impl Display) {
        if self.verbosity != Verbosity::Quiet {
            let verb = self.paint(GREEN, verb);
            self.write(&format!("{verb} {rest}\n"));
        }
    }

    /// A line without a verb, such as `Cache: /home/me/.cache/knapsac` of
    /// `knapsac cache list`. `--quiet` leaves it out, as a status line.
    pub fn note(&self, text: impl Display) {
        if self.verbosity != Verbosity::Quiet {
            self.write(&format!("{text}\n"));
        }
    }

    /// What another program wrote, such as a call of `sac2c`, as one block,
    /// with a line break at the end if it has none. `--quiet` does not leave
    /// it out, because it may hold warnings.
    pub fn block(&self, text: &str) {
        if text.ends_with('\n') {
            self.write(text);
        } else {
            self.write(&format!("{text}\n"));
        }
    }

    /// With `--verbose`, the status line `Running <command line>` for a call
    /// of `git` or `sac2c`.
    pub fn running(&self, command: &Command) {
        if self.verbosity == Verbosity::Verbose {
            self.status("Running", command_line(command));
        }
    }

    /// A warning: the `warning:` line, yellow with colours, and the details
    /// below it, indented by two spaces. `--quiet` does not leave it out.
    pub fn warning(&self, message: impl Display, details: &[&str]) {
        self.message(YELLOW, "warning:", message, details);
    }

    /// An error, in the same form as a warning, with `error:` in red.
    pub fn error(&self, message: impl Display, details: &[&str]) {
        self.message(RED, "error:", message, details);
    }

    fn message(&self, color: &str, label: &str, message: impl Display, details: &[&str]) {
        let mut text = format!("{} {message}\n", self.paint(color, label));
        for line in details {
            text += &format!("  {line}\n");
        }
        self.write(&text);
    }

    fn paint(&self, color: &str, text: &str) -> String {
        if self.color {
            format!("{color}{text}{RESET}")
        } else {
            text.to_string()
        }
    }

    fn write(&self, text: &str) {
        let mut stream = self.stream.lock().unwrap_or_else(PoisonError::into_inner);
        // Nothing can be reported if standard error fails.
        let _ = stream.write_all(text.as_bytes());
        let _ = stream.flush();
    }
}

/// A command line as a shell would read it: the program and its arguments,
/// separated by spaces, and in single quotes where a shell would read them
/// otherwise.
fn command_line(command: &Command) -> String {
    shell_words(std::iter::once(command.get_program()).chain(command.get_args()))
}

/// Words as a shell would read them: separated by spaces, and in single
/// quotes where a shell would read them otherwise.
///
/// ```
/// use std::ffi::OsStr;
/// use knapsac::output::shell_words;
///
/// let words = ["sac2c", "-o", "a b", "it's"].map(OsStr::new);
/// assert_eq!(shell_words(words), r"sac2c -o 'a b' 'it'\''s'");
/// ```
pub fn shell_words<'a>(words: impl IntoIterator<Item = &'a OsStr>) -> String {
    words.into_iter().map(quote).collect::<Vec<_>>().join(" ")
}

fn quote(word: &OsStr) -> String {
    let word = word.to_string_lossy();
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_./=:,+@%^".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        word.into_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}
