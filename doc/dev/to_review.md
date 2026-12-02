# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

Steps that the user asked to review together: what each one did, what to check,
any decisions, and anything left undone.

### 3I6: Replace the old code

**What it did:** removed the old library, program and test support crate
(`src/lib`, `src/tool`, `src/test_support`) with all their tests and
dependencies, including `git2`. The root `Cargo.toml` is now the one package
`knapsac`, edition 2024, without a workspace, with `src/lib.rs` (only its crate
documentation) and `src/main.rs`, whose only dependency is `clap` 4.6.10, the
newest version. Removed What is implemented, Known problems, The refactor
branch and their parent page The current code (`doc/dev/README.md`), and the
links to them. Updated the checks in the procedures, `all_checks.py` and
`docs.sh` (no `--workspace`, no test support crate), the API reference page, and
the rule about running the program under *Tests* in the work instructions.

**What to check:**

- `knapsac -h` and `--help` print the help to standard output and exit with 0;
  `knapsac` without arguments prints it to standard error and exits with 2, as
  the [design](../design/command-line-interface.md#global-options) says. There is
  no `--version` yet, because it needs the version of `sac2c`'s options.
- The new rule under [Tests](claude.md#tests), and that the next bullets now
  speak of the cache and `KNAPSAC_TEST_DIR` instead of the registry and `-r`.
- All checks pass, also formatting, Clippy and API documentation, now that the
  old code is gone. 3I4 still has to remove *Known failures*.

**Small decisions:**

- `rust-version = "1.85"`: edition 2024 and `clap` 4.6.10 both need Rust 1.85.
  Also `publish = false` and a `description` in `Cargo.toml`.
- The help's text is the doc comment of `Cli`: "A package manager and build
  system for Single Assignment C (SaC)". `arg_required_else_help` gives the
  behaviour without a command.
- New program test `tests/help.rs` with two tests of the above. It runs without
  `KNAPSAC_TEST_DIR`, because `TestDir` does not exist yet; its comment says
  that 3I7 adds it. 3I7 also has to expect the warning line on standard error.
- Also removed `doc/dev/README.md` (The current code): it only described the
  audit of the old code, including the workspace, which the *Done when* rules
  out.
- Links from the finished phase 2 and from 3I6's own text to the removed pages
  became plain text. The [rule of the finished phases](done/index.md) only
  allowed updating links to moved files, so it now also says that a link to a
  removed page becomes plain text, and the wrap-up says the same.
- No problem from Known problems was kept: no later step names one.
- The wrap-up's item "Update the pages about the code" is removed, and so is the
  tick's line about those pages in finishing a step.
- Finishing a step now formats with `rustfmt --edition 2024`. The checks for
  documentation tests are `cargo test --doc`. The row for the test support
  crate is gone; 3I7 may add one for `knapsac::testing`, which all tests will
  use.
- The API reference lists only `knapsac`: `cargo doc` does not document a
  program with the same name as the library.
- `all-checks.md` still runs `cargo fmt --all -- --check`; `--all` is harmless
  without a workspace.

**Left undone:**

- RustRover changed `.idea/knapsac.iml` while the step ran (it added `tests`).
  The file still lists the old source folders. Not committed: it is the IDE's
  file. Decide whether to clean it up or leave it to the IDE.
- I ran the built program for its help without `KNAPSAC_TEST_DIR`; it uses no
  files yet.

### 3I4: Known failures in the checks

**What it did:** nothing was left to fix in the code: after 3I6, all checks pass
(`all_checks.py`: 8 passed, also formatting, Clippy and API documentation, and
`cargo doc` gives no warnings). Removed *Known failures* from
[all checks](procedures/all-checks.md), and the references to it in the
[work instructions](claude.md#steps-and-phases), the exceptions in
[finishing a step](procedures/finish-step.md#the-checks) and the *All checks*
item's results.

**What to check:**

- The rule "A check may fail between steps, but not between phases" in the work
  instructions now has no exception, and the *All checks* item fixes all
  failures.

**Small decisions:**

- The links to the removed section in the finished phases 1 and 2 became plain
  text. The [rule of the finished phases](done/index.md) and step 5 of the
  [wrap-up](procedures/wrap-up.md) now also allow this for a removed section,
  not only a removed page. The link in 3I4's own text now points to the page.

**Left undone:** nothing. No tests changed.

### 3I8: Library for property tests

**What it did:** added `proptest` 1.11.0 (the newest, which needs Rust 1.85 like
the rest) as a development dependency. The shared configuration is
`config()` in the new test-only module `src/proptest_config.rs`: `proptest`'s
defaults with `failure_persistence: None`. Its tests in
`src/proptest_config_test.rs` are a unit test that the regression files are off,
and a small property test, which uses the configuration, that a runner with it
finds a failing input and shrinks it to the smallest one. The
[conventions](conventions.md#tests) now say how a `proptest!` block uses the
configuration.

**What to check:**

- The property test passes. With `max_shrink_iters: 0` added to `config()` on
  purpose, it fails (`minimal failing input: limit = 21`), and no
  `proptest-regressions/` directory appears. With `failure_persistence: None`
  also removed, `proptest` wrote `proptest-regressions/proptest_config_test.txt`
  in the repository root, so the setting is what keeps it away. I removed that
  file and directory, which the test had just made, and restored the code.

**Small decisions:**

- The module name `proptest_config` and its function `config()`, `pub(crate)`
  and only under `#[cfg(test)]`. It cannot be in `knapsac::testing` (3I7),
  because that module is compiled without `cfg(test)` and a development
  dependency is not available there. Tests in `tests/` cannot use it either;
  none need `proptest` yet.
- `proptest` keeps its default features (`fork`, `timeout` and so on), which
  pull in `tempfile` and `rusty-fork`; they are unused while `fork` stays off.
- The property tested is about the configuration itself, because the library
  has no code yet. Phase 12 adds the real property tests.

**Left undone:** nothing. No tests changed or removed.

### 3I7: Restrict file access

**What it did:** implemented [restricted file access](../design/file-access.md).

- `Cargo.toml` has the feature `real-directories`. Its `compile_error!` is in
  `src/real_directories_guard.rs`, a file without dependencies, so that a test
  can compile it on its own with `rustc`.
- New public module `knapsac::file_access` (`src/file_access.rs`): the global
  set of test directories with `add_test_dir`, the checks (`check_path`), the
  checked operations (`read`, `read_to_string`, `write`, `create_dir`,
  `create_dir_all`, `remove_file`, `remove_dir`, `remove_dir_all`, `rename`,
  `read_dir`, `metadata`, `symlink_metadata`, `exists`), the read-only
  `find_program` and `list_dir`, and for Git `check_remote`, `git_command`,
  `run_git` and `repository_root`. Its errors are `FileAccessError` (with
  `NotATestDir` as the reason a directory is refused), contained in the new
  `knapsac::Error`.
- New module `knapsac::testing` (`src/testing.rs`) with `TestDir`: `new`,
  `path`, `join` (the check for a single name, from the old test support
  crate), `file`, `dir`, `repository` and `bare_remote`, both with one commit
  on `main` of the files that the test gives. It has a documentation example
  that shows its import.
- The program prints the warning first on every call, then adds
  `KNAPSAC_TEST_DIR` or stops with its error (exit code 1), then parses the
  command line. With the feature, neither happens.
- `tests/help.rs` now runs the program in a `TestDir` with `KNAPSAC_TEST_DIR`,
  and expects the warning. New `tests/file_access.rs` tests the program's
  warning and errors, and the feature's guard.

**What to check:**

- `cargo test`: 29 unit tests, 6 program tests and the documentation example
  pass. With the check of `checked` broken on purpose (every path accepted),
  8 tests of `file_access_test.rs` fail.
- `cargo check --features real-directories` stops with the `compile_error!`;
  `cargo build --release --features real-directories` and Clippy with
  `--release --features real-directories -- -D warnings` pass. I did not run
  that program.
- The error without `KNAPSAC_TEST_DIR`, in `tests/file_access.rs`:
  `error: KNAPSAC_TEST_DIR is not set, and this KnapSaC only works in a test directory; a build for real use needs the feature `real-directories``.

**Small decisions:**

- **`thiserror` 2.0.21 as a dependency.** The step does not name it, but the
  [conventions](conventions.md#errors) say that each area's error enum is
  written with `thiserror`, and that `knapsac::Error` contains them all. Check
  that this is what you want; it is the first dependency besides `clap`.
- The program checks `KNAPSAC_TEST_DIR` before it parses the command line
  ("when it starts"), so `--help` also needs it. The warning still comes first.
- There is no `--quiet` or `--version` yet. The test of the warning runs them
  anyway: clap then reports an unknown option after the warning.
- The checked operations act on the given path, not on the resolved one, so
  that `remove_file` on a symbolic link removes the link. A link whose target
  is outside is refused, also for removing the link itself.
- `..` after a part that does not exist removes that part again, as text. A
  loop of symbolic links is an error after 40 links, like Linux.
- "No Git repository contains it" is checked by looking for `.git` (a
  directory or a file) in the directory and each parent, without running
  `git`. A bare repository above the directory is not noticed.
- `git_command` also removes `GIT_DIR`, `GIT_WORK_TREE`, `GIT_CONFIG_PARAMETERS`
  and similar variables (list `GIT_VARIABLES`) without the feature, because
  they would make `git` use another repository or settings.
- `repository_root` sets `GIT_CEILING_DIRECTORIES` to the test directories
  that contain the directory, and `LC_ALL=C`, because it recognizes "not a git
  repository" by its text.
- `check_remote` refuses `file://host/…`, an empty URL, every `…://` other than
  `file://`, and `host:path` without a `/` before the `:`, as `git` reads that
  as SSH.
- `find_program` takes the value of `PATH` as an argument, because only the
  program reads the environment. Empty parts of it are skipped.
- `list_dir` follows a symbolic link, and gives the link itself if its target
  is missing.
- `TestDir` names its directory `knapsac-test-<pid>-<n>` and makes it with
  `std::fs::create_dir`. `bare_remote` commits from a temporary work tree
  `.<name>.files` next to it, which it removes with the index. The commits
  use `--template=`, `init.defaultBranch=main`, a fixed author and
  `--no-verify`.
- The test of the feature compiles only the guard file with `rustc`, with
  `--cfg feature="real-directories"`: it compiles with
  `-C debug-assertions=off`, and not with `debug-assertions=on`, `--test` or
  `--cfg doctest`. A nested `cargo` would write Cargo's own files outside the
  test directory. It uses `rustc` from `PATH`.
- Program tests of file access are in `tests/file_access.rs`, which is not a
  command.
- `report` in `main.rs` prints `error:` and each cause indented. With the
  feature, nothing uses it yet, so it has an `expect(dead_code)` there.

**Changed tests:** `tests/help.rs` runs with `KNAPSAC_TEST_DIR` set to a
`TestDir` and in it, as its comment from 3I6 announced, and expects exactly the
warning on standard error where it expected nothing.

**Left undone:**

- "A remote is refused before `git` runs" is tested on `check_remote` only,
  because no code runs `git` with a remote yet. The steps that do must call it.
- The defaults inside the test directory (`<dir>/cache`, `<dir>/settings.toml`)
  and the checks of `KNAPSAC_HOME`, `KNAPSAC_SETTINGS` and `KNAPSAC_INDEX`
  come with the steps that use them.
- The check of `git --version` (2.24 or newer) is not part of this step.

## Review findings

Findings from the current design check or full review.
