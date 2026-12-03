# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

Steps that the user asked to review together: what each one did, what to check,
any decisions, and anything left undone.

### 12I1: the configuration file

**What it did.** `KnapSaC.toml` is read with `toml_edit` 0.25.15 (your
decision; named with its reason in the conventions under *The crate*), and
the library's modules are found on disk. New library modules:

- `knapsac::configuration`: `Configuration::read` and `::parse`, the data
  model (`Configuration`, `Package`, `Library`, `Executable`, `Profile`,
  `Dependency`, `GitReference`, `PackagePath`), `ConfigurationError`
  (`Syntax`, `Invalid` with path, line, field and `Problem`) and `FILE_NAME`,
  which `project.rs` now uses.
- `knapsac::identifiers`: `PackageName`, `ExecutableName`, `ProfileName`,
  `ModuleName`, `Commit` (made lowercase) and `RefName` (the rules of
  `git check-ref-format`), with `IdentifierError`. 12I2 can use them.
- `knapsac::git_url`: `GitUrl` with the five checks of the design, and
  `GitUrlError` with a `Refusal`.
- `knapsac::library::find_modules`, with `LibraryError`: the flat set of
  modules, and the checks of each executable's `main`.

Tests: `src/configuration_test.rs`, `src/identifiers_test.rs`,
`src/git_url_test.rs`, `src/library_test.rs`, with property tests that
reading any text, and any mix of pieces of a `KnapSaC.toml`, never panics.
No existing test was changed or removed.

**What to check.** `cargo test`; the error texts, for example:

```text
error: `/p/KnapSaC.toml`, line 9: invalid `dependencies.fft.git`
  the URL `ext::sh` is refused
  it has the form `ext::<address>`, for which `git` runs a helper program
```

**Small decisions.**

- The form of an error: `` `<path>`, line <n>: invalid `<field>` `` with the
  broken rule as its cause, and `` `<path>`, line <n>: this is not valid TOML:
  <message> `` for a syntax error. The field is dotted
  (`dependencies.fft.git`, `profile.fast.sac2c`), without an index for an
  entry of a list (`executable.main`, `library.dirs`). A missing field gets
  the line of its table.
- `toml_edit` with its default features (`parse`, `display`); `display` is for
  12I2 and later edits. Other forms of the same TOML are accepted, such as
  `package = { … }`, `executable = [{ … }]` and dotted keys.
- A file without `[package]` may only have `[packages]`, as the design says;
  `[library]`, `[[executable]]`, `[profile]` or `[dependencies]` without it are
  an error. An empty file reads as a file that describes no package; there is
  no rule against it, and a command that needs the package reports it.
- A profile called `exec` is refused, since profile names follow "the rules for
  package names", which include `exec`.
- Version requirements are kept as text; version resolution (phase 14) parses
  them. The rule that only the project and its path dependencies may have path,
  branch or `rev` dependencies needs to know where a file comes from; 13I4
  applies it.
- Paths in the package (`dirs`, `main`, `[packages]`) leave out `.` and empty
  parts, so `./src/` is `src` and `.` is the package itself; overlap compares
  whole parts (`src` and `src2` do not overlap). A `[packages]` directory must
  not be the root. `relative-path` must not start with `/`, `absolute-path`
  must, and neither may be empty.
- A directory in `dirs` inside `target/` or `.git/` (such as `target/debug`)
  is refused too, not only one that is or contains them, because it would
  take in built files. A `.git` file, as in a worktree, counts.
- `find_modules` also checks each `main`: no symbolic link on its way, a
  regular file (a missing `main` is a file-access error), and not one of the
  library's modules. The package directory itself may be reached through a
  link.
- URLs: a scheme is compared without case (`HTTPS://` is allowed, as the keys
  lowercase it); a `<transport>::` is found as `git` does
  (`is_urlschemechar`); an IPv6 host in `[…]` may hold hexadecimal digits, `:`
  and `.`.
- A ref name may start with `-`, as `git check-ref-format` allows; it is only
  used after `refs/heads/` or `refs/tags/`.
- The FIFO in the test is made with the `mkfifo` program, since `std` has no
  call for it and `libc` is not a dependency.

**Left undone.** Nothing of the step.

### 12I4: the rules of every command

**What it did.** The program now has the global options `--quiet`,
`--verbose`, `--color auto|always|never`, `--sac2c <path>` and `--version`
(all `global = true`), an empty list of commands, and a `Context` that the
commands will get: the `Output` and the way to find the project and `sac2c`.
New library modules:

- `knapsac::output`: `Output` (status lines, `Running <command line>` with
  `--verbose`, warnings and errors in the design's form, with colours),
  `Verbosity` and `ColorChoice`.
- `knapsac::project::find_project`, with `ProjectError::NotFound`, which
  suggests `knapsac init`. The search stops at the test directory.
- `knapsac::sac2c::find_sac2c`, with `Sac2cError` (`NotInPath`, `NotFound`),
  on top of the existing `file_access::find_program`.
- `knapsac::testing`: `TestDir::program` (an executable stand-in) and
  `OutputBuffer` (a stream for `Output` in tests).

Tests: `src/output_test.rs`, `src/project_test.rs`, `src/sac2c_test.rs`,
`tests/command_line.rs`; `src/main_test.rs` was changed to test `report`
through an `Output` instead of the removed `error_text`, and has two new tests
(the missing project, and causes after details).

**What to check.** `cargo test`; `knapsac --help` in a test directory (the
step could not look at it, see below); the error texts in `sac2c.rs` and
`project.rs`.

**Small decisions.**

- Module and type names: `output`, `Output`, `Verbosity`, `ColorChoice`
  (`colors`), `project`, `find_project`, `ProjectError`, `sac2c`,
  `find_sac2c`, `Sac2cError`, `Sac2cOrigin`, `OutputBuffer`,
  `TestDir::program`.
- Error texts that the design leaves open:
  ``could not find `KnapSaC.toml` in `<dir>` or any parent directory`` with
  the detail ``To make this directory into a new project, run `knapsac init`.``,
  and
  for a name without `/` from `--sac2c` or `KNAPSAC_SAC2C` that `PATH` lacks:
  `sac2c not found in PATH: sac2c_d (from --sac2c)`.
- An empty `KNAPSAC_SAC2C` counts as not set. `NO_COLOR` counts as set with
  any value, also an empty one, as the design says (no-color.org ignores an
  empty value).
- A relative part of `PATH` is relative to the given current directory; an
  empty part is still left out, as `find_program` already did.
- Colours are ANSI codes, bold: green verb, yellow `warning:`, red `error:`.
  Status lines are not right-aligned as in Cargo, since the design's example
  `Removed 1204 files, 312.5 MiB` is not.
- `knapsac` with only global options, such as `knapsac --quiet`, prints the
  help to standard error and exits with 2, like `knapsac` alone.
- The warning about `real-directories` and the error for a missing
  `KNAPSAC_TEST_DIR` come before the options are read, so they have no
  colours.
- `clap` handles `--version` and `--help` before it checks the options, so
  `knapsac --quiet --verbose --version` prints the version; the test uses
  `knapsac --quiet --verbose`.
- `clap`'s own errors (code 2) follow `clap`'s colour rules (terminal,
  `NO_COLOR`), not `--color`, which is not read yet when they are printed.
- Temporary until the commands exist: `Context::project`, `Context::sac2c`
  and `Context::current_dir` carry `#[expect(dead_code)]`, and `run` carries
  `#[expect(unused_variables)]`, each with the step or phase that uses them.

**Left undone.**

- **Exit code 130:** KnapSaC installs no handler for Ctrl-C, so the signal
  stops it, which a shell shows as 130 with nothing printed. Waiting for the
  program while it runs (`knapsac run`, 15I3) needs a handler, which needs
  `libc` or a crate such as `ctrlc`, a dependency for that step to decide.
- **`--verbose`** has `Output::running`, but `run_git` does not call it yet:
  the commands that run `git` and `sac2c` pass their `Output` when they come.
- **Refused command:** running the built program in a `mktemp -d` test
  directory to look at the help was refused (reads outside the working
  directories need approval). The tests run the program instead. The empty
  directory `/tmp/claude-1000/knapsac-nFN30T` is left over.

### 12I2: the lock file

**What it did.** New library module `knapsac::lock_file`:
`LockFile::read` (gives `None` without a file), `::parse`, `::to_text` and
`::write`, the data model (`LockFile` with `LockedPackage`s by name,
`PackageKind`: `Project`, `Repository`, `RelativePath`, `AbsolutePath`;
`Repository` with `Source` and `Reference`: `Version`, `Branch`, `Rev`), and
`LockFileError` (`Syntax`, `Format`, `Invalid` with path, line, package, field
and a boxed `Problem`), plus `FILE_NAME`, `TEMPORARY_FILE_NAME` and `FORMAT`.
`knapsac::Error` has a new variant `LockFile`. New dependency `semver` 1.0.28,
which the design names for versions.

Tests: `src/lock_file_test.rs`, with the design's example read and written
back unchanged, a test for each check of the *Done when*, the writes through
`.KnapSaC.lock.tmp` (also a leftover that is a symbolic link, which is removed
and not followed), and property tests that writing and reading any lock file
changes nothing, that another order of packages and of `dependencies` gives
the same file, and that reading any text never panics. No existing test was
changed or removed.

**What to check.** `cargo test`; the error texts, for example:

```text
error: `/p/KnapSaC.lock`, line 10: invalid `commit` of package `p`
  Remove `KnapSaC.lock` to choose every version again.
  `3147…` is not in lowercase, as a commit in `KnapSaC.lock` is
```

and `` `/p/KnapSaC.lock` has format 2, so another version of KnapSaC wrote
it; this version reads format 1 `` (no suggestion).

**Small decisions.**

- **The design's table and example disagreed on the order of the fields**:
  the table had `dependencies` second, the example last. The *Done when*
  requires the example to be written back unchanged, so the `dependencies` row
  moved to the end of the table in `versions-and-lock-file.md`. Please confirm.
- The file is written as plain text, in the example's layout; `toml_edit` only
  writes each string (quoted and escaped, sometimes as `'…'`). Reading uses
  `toml_edit` as for `KnapSaC.toml`. Added one sentence to the conventions.
- Checks that the design implies but does not list, please confirm: two
  `[[package]]` with one name, and a name twice in `dependencies`, are errors
  (the lock file refers to packages by name); a `version` with build metadata
  is an error (no tag gives one); a tag `v<version>` is only accepted for a
  package whose `dir` is `.` (a `v` tag is for the package in the root).
- An entry without `source`, `relative-path` and `absolute-path` is read as
  the project, so a repository entry that lacks `source` gets "`git` is not a
  field of the project; …" (the message explains the rule). An entry from the
  index without `version` and `tag` is reported on `version` with the line of
  its `[[package]]`.
- The top-level `version` is checked first: another integer is the format
  error even if the rest would not be valid; a non-integer is an invalid field.
  A file without `[[package]]` is valid. `package = [{ … }]` is accepted too.
- Paths are kept as `String` (they come from TOML strings and are written
  back as such), not `PathBuf`.
- The suggestion to remove the file is given for a syntax error and an
  invalid field, not for the format error or a failure to read the file.
- The model is not checked again when it is written: code that builds a
  `LockFile` must follow the checks (documented on `LockFile`).
- An interrupted write is tested by stopping after the crate-private first
  half, `LockFile::write_temporary`.

### 12I3: `knapsac init`

**What it did.** The first command. New library module `knapsac::init`:
`init(&InitOptions, Option<Ask>, &Output)`, `InitOptions` (`dir`, `name`,
`lib`, `git`, `existing_project`), `Ask` (the question, `None` without a
terminal), `module_name` (CamelCase), and `InitError` (`InvalidName`,
`NotADirectory`, `AlreadyAPackage`, `Exists`, `NotEmpty`, `Cancelled`,
`Question`, `FileAccess`) with its suggestions. `knapsac::Error` has a new
variant `Init`. `main.rs` has the command `init` with its five options, and
asks on the terminal. `init` checks everything first, then creates the
missing directories, `src/`, `KnapSaC.toml`, the source file and
`.gitignore`, and runs `git init` last; after a failure it undoes this.

Tests: `src/init_test.rs` (22 tests: both kinds of project, read back with
`Configuration::read` and `find_modules`, missing parents, empty and
non-empty directories with both answers, a failed question and
`--existing-project`, no terminal, an existing `KnapSaC.toml`,
`src/main.sac`, `src/MyMatrix.sac` and `src/`, a file `src`, a path through
a file, a working tree, invalid names and `exec`, `.gitignore` in six forms ×
with `git init`, in a working tree and with `--no-git`, and a failed
`git init` on a read-only, empty `.git`, which is kept) and `tests/init.rs`
(9 tests of the program: the status line, `--path`, `--lib`, `--quiet`,
`--verbose`, no terminal, `--name` and directory names, the help, and a failed
`git init` with a fake `git` that makes `.git` and fails, both in a new
directory with missing parents and in an existing one with `.gitignore`,
`notes.txt` and `src/`). No existing test was changed or removed.

**What to check.** `cargo test`; the messages, for example:

```text
Created package matrix (executable) in /p/matrix
error: `/p/matrix` is not empty, and there is no terminal to ask whether to add the project to it
  To add the project to it without asking, use `--existing-project`.
error: the name of the directory `/p/My Project` is not a valid package name
  To give the package another name, use `--name <name>`.
  `My Project` is not a valid name: a name consists of …
```

**Small decisions.**

- **Answering no is an error** (exit code 1): "cancelled, because `<dir>` is
  not empty; nothing was changed". The design only says that it cancels.
- **The status line** `Created package <name> (executable|library) in <dir>`;
  the design names none for `init`.
- **The question** goes to standard error: `` `<dir>` is not empty. Add the
  project to it? [y/N] ``. Only `y` and `yes`, in any case, mean yes; an empty
  line or the end of input is no. There is a terminal when standard input is
  one.
- **An invalid `--name`**, also `exec`, is a wrong argument and exits with 2
  through `clap`, as the design's exit codes say for an invalid argument. An
  invalid name of the directory exits with 1 and suggests `--name`.
- **Every check comes before the question**, so the user is not asked and
  then refused: `KnapSaC.toml`, the source file, reading `.gitignore`, and
  Git. Two failures that `create_dir` would also give are reported before
  anything changes: a `src` that is not a directory, and a `--path` through a
  file (`` `<path>` is not a directory ``).
- **`.gitignore` is written before `git init`**, so that `git init` comes
  last, and a failed `git init` gives `.gitignore` its old contents back.
  `/target/` counts as present only as an exact line (a trailing `\r` is
  ignored); `target/` does not count. A missing newline at the end is added
  first.
- **The default name** is the base name of the path after removing `.` and
  `..` as text, so `--path sub/..` gives the current directory's name.
- **What cannot be undone** is printed as a warning, ``while undoing `init`:
  cannot remove …``, with its cause, after which the error follows.
- The test of a read-only `.git` prints "skipped" and passes when it runs as
  root, where permissions do not stop `git`.

**Left for later, please decide.**

- `--verbose` shows `git init`, but not the `git rev-parse --show-toplevel`
  that `file_access::repository_root` runs to look for a working tree, because
  that function has no `Output`. The design says that `--verbose` shows every
  call of `git`. Recommend: give `repository_root` the `Output` in the step
  that next changes it, or now in a small step.
- A `.git` file that points nowhere, a bare repository or a `.git` directory
  as `--path` make `git rev-parse` fail with another error than "not a git
  repository", so `init` stops with that `git` error before it changes
  anything. That seems right, but the design does not say it.

## Review findings

Findings from the current design check or full review.
