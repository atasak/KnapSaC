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

## Review findings

Findings from the current design check or full review.
