# Phase 2: safe tests

This phase comes directly after the workflow. It makes the tests safe. Later
phases cannot check their code without this. It does not depend on
[the decision about the refactor branch](../roadmap.md), and has no design steps
or design check.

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

Steps 2I2 and 2I4 change KnapSaC's code, so they are in [phase 3](phase-3.md).
Step 2I3 is now in [unplanned work](../unplanned-work.md#automatic-checks).

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).
  **Not finished:** the review, the checks and the check for dependency updates
  are done. Findings R1 to R13 are in [To review](../to_review.md), and no
  decisions have been made yet. Still to do: discuss them with the user, at most
  5 at a time, and then plan the work. Only that page and this note changed.

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
