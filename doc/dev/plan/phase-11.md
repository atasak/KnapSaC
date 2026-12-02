# Phase 11: a clean start

This phase removes the old code and sets up the new crates and the checks. It has
no design steps or design check, because [phase 10](phase-10.md) designs it. The
steps are a starting point, which phase 10 revises. It adds a *Done when* where
one is missing.

- [ ] 3I6: **Replace the old code** (10D1, 3D8; after 2I1). Remove the old library
  and program with their tests, and all dependencies that are no longer used. Set
  up the new crates. At first, the program only has its basic help. Use the
  newest suitable `clap`, at least 4.6.10, and check which version of Rust it
  needs. Keep the test support crate if phase 10 decides so.
    - Remove [What is implemented](../implemented.md),
      [Known problems](../problems.md) and [The refactor branch](../roadmap.md),
      which describe the old code, and the links to them. Keep any problem that a
      later step still needs, in that step.
    - Update the development pages and the procedures.
    - The reason for the permanent rule about a temporary registry, under
      [Tests](../claude.md#tests), mentions `initialize` and problem 1. Replace
      the rule: only run the program when it is built without
      `real-directories`, with `KNAPSAC_TEST_DIR` set to a new directory made
      with `mktemp -d` (see
      [restricted file access](../../design/file-access.md)). Keep the rule's
      purpose: tests never touch real files.

  *Done when:* no old code is left, the workspace builds, its tests pass, and the
  program shows its help. Formatting, Clippy and API documentation may still have
  failures that existed before this step. 3I4 fixes these.
- [ ] 3I4: **Known failures in the checks** (after 3I6). 3I6 removes the code with
  the Clippy and API documentation failures. Fix the formatting that is left, and
  anything else that still fails. Remove
  [Known failures](../procedures/all-checks.md#known-failures) from the
  procedure, and the references to it. *Done when:* formatting, Clippy and API
  documentation pass, and all tests pass.
- [ ] 3I5: **Update `git2`** (after 2I1, 3I4). Only if phase 10 keeps the test
  support crate or uses `git2`. KnapSaC itself runs the `git` program instead
  (10D4), so only the test support crate can still need it. Update it from 0.14.4 to the newest version. Read
  the release notes first: in 0.21.0, many functions that return text now return
  a `Result`. Do not hide these errors. Read the advisories for CVE-2024-24575 and
  CVE-2024-24577, and record whether they affect KnapSaC. Since 0.21.0, HTTPS and
  SSH are off by default. In `src/test_support`:
    - **Before the first clone test,** check in the new libgit2 how it finds
      repositories, and which settings change where a clone reads or writes.
      `changes_clone` was checked against libgit2 1.4.5. Update it if needed, and
      check whether the exception in the [conventions](../conventions.md#tests)
      is still needed.
    - Nothing tests that `assert_safe_to_clone` refuses unsafe settings. Make it
      `pub(crate)`, and test it with a configuration file in a `TestDir`, opened
      with `Config::open`. Include a safe setting, one without a value, a
      mixed-case `insteadOf`, and `core.worktree`. Check for the exact setting in
      each error. Replace the test of the private `changes_clone`. Also test a
      wrong root in `assert_repository_root`.
    - `assert_no_repository` uses `Repository::discover`, which finds **and
      opens** a repository. It could miss a parent repository that cannot be
      opened. Use a function that only finds the path, if there is one. Otherwise,
      describe the limit in its comment.
- [ ] 3I8: **Library for property tests** (3D8; after 3I6). Add the library
  that phase 10 chooses, only as a development dependency. *Done when:* a small
  property test passes, and fails if the rule that it tests is broken on purpose.
- [ ] 3I7: **Restrict file access** (3D11, 3D8; after 3I6). Implement
  [restricted file access](../../design/file-access.md): the feature
  `real-directories` and its `compile_error!`, the warning that every call
  prints without it, the global set of test
  directories with `KNAPSAC_TEST_DIR` and `TestDir`, the checks of paths, and
  the checks and environment for `git`. Every later step that uses files,
  `git` or `sac2c` goes through these checks. *Done when:* tests show that paths
  outside a test directory are refused, also with `..`, a symbolic link, the
  parent of a new file and a missing directory; that each refused operation
  leaves all files unchanged; that a directory outside the system's temporary
  directory or inside a Git repository is not added; that a remote with
  `https`, `ssh` or a path outside is refused before `git` runs; that the
  program without `KNAPSAC_TEST_DIR` stops with its error; that every call,
  also with `--quiet`, `--help` and `--version`, starts with the warning; and
  that the feature
  with `debug_assertions` does not compile.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
