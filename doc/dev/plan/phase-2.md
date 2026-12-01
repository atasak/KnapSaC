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

- [x] **Full review** (*Procedures* in doc/dev/claude.md).
  Of the 13 findings, the ones about safe tests and incorrect text became 2I5
  and 2I6. The others are part of 3D9 or 3I5. R13, the known failures, is
  already covered by 3I4.

- [x] 2I5: **Remaining test safety** (after 2I1; R1, R2, R8).
    - `test_save_relative` in `src/lib/src/registry_test.rs` saves to
      `./registry.json`. Only the check that it tests prevents it from writing to
      `src/lib/`. Use a relative path to a file in a new `TestDir` instead:
      enough `..` parts to reach the root, followed by the directory's path. Also
      check that the file does not exist afterwards. Do not change the current
      directory, because tests run in parallel.
    - `finds_parent_repository` in `src/test_support/src/lib_test.rs` also passes
      if its setup fails with the same message. Expect text that includes
      `package/nested`, which only the last check can give.
    - `remote()` in `src/test_support/src/lib.rs` checks the settings of the bare
      remote. A conditional setting (`includeIf`) can apply only to the clone,
      because libgit2 compares it with each repository's own Git directory and
      `HEAD`. It could then make the clone use another location, including the
      network, or write outside the `TestDir`. This needs unusual settings, and
      **the user accepts this risk**. Do not change the check. Describe the limit
      and the decision in the code comments and in the exception in the
      [conventions](../conventions.md#tests).

  *Done when:* both tests check this, the limit is described in both places, and
  `cargo test --workspace` passes.
- [ ] 2I6: **Incorrect text** (after 2I5; R6, R10, R11).
    - *Tools* in the [work instructions](../claude.md#tools): the settings no
      longer contain rules about tests. Name only the Git rules, and use a Git
      example instead of `cargo +stable test`. Keep the rules for running the
      program and testing Git.
    - [Unplanned work](../unplanned-work.md#workflow): running a phase unattended
      no longer has to wait for 2I1. It must still wait until one phase has been
      completed step by step.
    - Ask the user to remove "Read it before running any tests." from
      `.claude/skills/all-checks/SKILL.md`, which is read-only in the sandbox.
    - [README](../README.md#lines-of-code): the library no longer has 940 lines.
      Count it again after 2I5, including its test files. Say that the figure
      leaves out `src/test_support`.
    - [What is implemented](../implemented.md#commands): the `download` command
      was not run, but a documentation test runs `Package::download` with a local
      repository. Say both.
    - [Known problems](../problems.md): problem 2 is fixed, but is under
      *Confirmed defects* "in the current code". Keep its number and make this
      clear. If its heading changes, update the links to it.
    - Call `src/test_support` the "test support crate". "Test package" is the
      KnapSaC package from the audit.
    - [Finishing a step](../procedures/finish-step.md#the-checks): require
      `cargo test --workspace` when the test support crate, a `Cargo.toml` or
      `Cargo.lock` changes. For the last two, also require the build and Clippy.

  *Done when:* each text is corrected, the user has edited the skill, and the
  book and the link check pass.

  **Not finished:** all the other text is corrected. Still to do: the user
  removes the sentence from the skill. Then run the book and the link check,
  remove this note, tick the step, and update its entry in
  [To review](../to_review.md). Commit the skill too. There are no open
  decisions. Changed: the README, the work instructions, the conventions, *What
  is implemented*, *Known problems*, *Finishing a step*, unplanned work, *To
  review* and this note.

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
