# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

Steps that the user asked to review together: what each one did, what to check,
any decisions, and anything left undone.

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

## Review findings

Findings from the current design check or full review.
