//! The arguments of a call of `sac2c` on a file, which building, scanning and
//! `knapsac debug` put together in their own order (see "The calls of
//! `sac2c`" and "`knapsac debug`" in `doc/design/building-and-running.md`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::Target;
use super::command_line::GivenOption;

/// The arguments of a call of `sac2c`, which start with `-t <target>`, and
/// end with the file.
#[derive(Debug, Clone)]
pub(crate) struct Arguments(Vec<OsString>);

impl Arguments {
    /// `-t <target>`.
    pub(crate) fn new(target: &Target) -> Self {
        Arguments(vec![OsString::from("-t"), OsString::from(target.as_str())])
    }

    /// Adds the words of `options`, as they were written.
    pub(crate) fn options<'a>(
        mut self,
        options: impl IntoIterator<Item = &'a GivenOption>,
    ) -> Self {
        for given in options {
            self.0.extend(given.words());
        }
        self
    }

    /// Adds `-o <out>`.
    pub(crate) fn output(mut self, out: &Path) -> Self {
        self.0.push(OsString::from("-o"));
        self.0.push(out.as_os_str().to_os_string());
        self
    }

    /// Adds `-T <dir> -L <dir>` for each of `dirs`, the build directories of
    /// the modules that the file uses.
    pub(crate) fn uses(mut self, dirs: &[PathBuf]) -> Self {
        for dir in dirs {
            for option in ["-T", "-L"] {
                self.0.push(OsString::from(option));
                self.0.push(dir.as_os_str().to_os_string());
            }
        }
        self
    }

    /// Adds `-Xp -I<dir>` for each of `dirs`, the include directories of the
    /// file's C files and of the modules that it uses.
    pub(crate) fn include_dirs(mut self, dirs: &[PathBuf]) -> Self {
        for dir in dirs {
            let mut flag = OsString::from("-I");
            flag.push(dir);
            self.0.push(OsString::from("-Xp"));
            self.0.push(flag);
        }
        self
    }

    /// Adds `-E <dir>` for each of `dirs`, the directories of the libraries
    /// for `linkwith` that build scripts made.
    pub(crate) fn library_dirs(mut self, dirs: &[PathBuf]) -> Self {
        for dir in dirs {
            self.0.push(OsString::from("-E"));
            self.0.push(dir.as_os_str().to_os_string());
        }
        self
    }

    /// The arguments of a call that compiles the C file `source` into
    /// `object`, with `-cc <command>`: `ccmod` for a module, `ccprog` for
    /// an executable.
    pub(crate) fn c_file(mut self, command: &str, object: &Path, source: &Path) -> Vec<OsString> {
        self.0.push(OsString::from("-cc"));
        self.0.push(OsString::from(command));
        self.output(object).file(source)
    }

    /// The arguments of a call that compiles `file`.
    pub(crate) fn file(mut self, file: &Path) -> Vec<OsString> {
        self.0.push(file.as_os_str().to_os_string());
        self.0
    }

    /// The arguments so far, without a file: for a build script, which adds
    /// `-cc`, `-o` and a C file itself.
    pub(crate) fn words(self) -> Vec<OsString> {
        self.0
    }

    /// The arguments of a call that lists what `file` uses, with `-M`.
    pub(crate) fn scan(mut self, file: &Path) -> Vec<OsString> {
        self.0.push(OsString::from("-M"));
        self.file(file)
    }
}
