# Phase 2: safe tests

This phase comes directly after the workflow. It makes the tests safe and runs
them automatically. Later phases cannot check their code without this. It does
not depend on [the decision about the refactor branch](../roadmap.md), and has no
design steps or design check.

**It only changes the tests, not what KnapSaC does.** If the tests cannot be made
safe without changing other code, stop and ask the user. If a test shows a bug in
KnapSaC, do not fix it here. Discuss the test with the user, and plan the fix for
phase 3 or later. Formatting, Clippy and API documentation may still have their
[known failures](../procedures/all-checks.md#known-failures) until 3I4.

- [x] 2I1: **Safe tests** (stands alone). Fix
  [problem 2](../problems.md#2-the-tests-affect-files-outside-the-project) in the
  unit tests **and** the documentation tests:
    - Give each test its own new temporary directory. If this needs a new
      dependency, ask the user first.
    - Replace clones from GitHub with temporary local repositories.
    - Make the `should_panic` tests check for the intended error.
    - Make `test_save` work on its own.

  **Do not run any tests until all of them have been rewritten.** First, read
  every unit test and documentation test. Search for `temp_dir`, fixed file
  names, URLs, and code that deletes files. Show the user the results, and ask
  before the first run. Then run the unit tests, followed by the documentation
  tests and the full test suite.

  When the tests are safe, remove the ban on running them from the root
  `CLAUDE.md`, the work instructions, the procedures and `all_checks.py`. Ask the
  user to remove the rules against `cargo test` and `cargo t` from
  `.claude/settings.json` before the first approved run. Keep the rules about
  running the program and testing Git operations.

  *Done when:* no test uses a shared path or the network, each unit test also
  passes on its own, `cargo test --workspace` passes twice in a row, the results
  are in [What is implemented](../implemented.md), and the ban is removed.
- [ ] 2I3: **Automatic checks** (after 2I1). Run builds and tests automatically
  on every supported platform. Ask the user which service and platforms to use.
  If a platform needs changes to KnapSaC's code, plan them for phase 3 or later,
  and ask the user whether to wait with that platform. *Done when:* the user has
  pushed the setup, and the checks pass on each chosen platform.

  **Note:** nothing has been set up yet. The user decided:
    - **Platforms:** Linux x86-64 and macOS on Apple Silicon. Not Windows,
      because SaC does not support it. Windows users can use WSL.
    - **Checks:** `cargo build --workspace --locked` and
      `cargo test --workspace --locked` on both platforms. Links, the session
      start hook's tests and the book only on Linux, with a fixed version of
      `mdbook`. Formatting, Clippy and API documentation are added in 3I4. Add
      this to 3I4 in this step.
    - **When:** every push to a branch, pull requests from forks, and manual
      starts. A newer push cancels the older run on the same branch, except on
      `main`.
    - **Rust:** the latest stable version, updated and printed in each run.

  **Open:** the service. The project is on GitHub now, but will probably move to
  its existing group later. Ask the user where that group is, and whether to set
  up the checks for GitHub now or for the group's service.

Steps 2I2 and 2I4 change KnapSaC's code, so they are in [phase 3](phase-3.md).

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
