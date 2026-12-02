# Phase 11: a clean start

This phase removes the old code and sets up the new crate and the checks. It has
no design steps or design check, because [phase 10](../done/phase-10.md) designs it. The
steps are a starting point, which phase 10 revises. It adds a *Done when* where
one is missing.

- [x] 3I6: **Replace the old code** (10D1, 3D8; after 2I1). Remove the old library
  and program with their tests, the test support crate in `src/test_support`,
  and all dependencies that are no longer used. Set up the one package of the
  [conventions](../conventions.md#the-crate), with its library and program, and
  without a workspace. At first, the program only has its basic help. Use the
  newest suitable `clap`, at least 4.6.10, and check which version of Rust it
  and edition 2024 need. `TestDir` comes back in 3I7.
    - Remove What is implemented (`doc/dev/implemented.md`), Known problems
      (`doc/dev/problems.md`) and The refactor branch (`doc/dev/roadmap.md`),
      which describe the old code, and the links to them. Keep any problem that a
      later step still needs, in that step.
    - Update the development pages and the procedures, including the
      [API reference](../../api.md), which lists the crates, and the checks in
      [finishing a step](../procedures/finish-step.md#the-checks) and
      [all checks](../procedures/all-checks.md), which use `--workspace` and
      the test support crate.
    - The reason for the permanent rule about a temporary registry, under
      [Tests](../claude.md#tests), mentions `initialize` and problem 1. Replace
      the rule: only run the program when it is built without
      `real-directories`, with `KNAPSAC_TEST_DIR` set to a new directory made
      with `mktemp -d` (see
      [restricted file access](../../design/file-access.md)). Keep the rule's
      purpose: tests never touch real files.

  *Done when:* no old code is left, the crate builds, its tests pass, and the
  program shows its help, the test support crate and `git2` are gone, and no
  page outside the finished phases describes the workspace. Formatting, Clippy
  and API documentation may still have failures that existed before this step.
  3I4 fixes these.
- [ ] 3I4: **Known failures in the checks** (3D8; after 3I6). 3I6 removes the code with
  the Clippy and API documentation failures. Fix the formatting that is left, and
  anything else that still fails. Remove
  [Known failures](../procedures/all-checks.md#known-failures) from the
  procedure, and the references to it. *Done when:* formatting, Clippy and API
  documentation pass, and all tests pass.
- [ ] 3I8: **Library for property tests** (3D8; after 3I6). Add `proptest`
  as a development dependency, with one shared configuration that turns off
  its regression files, as the [conventions](../conventions.md#tests) describe.
  *Done when:* a small property test passes, fails if the rule that it tests is
  broken on purpose, and leaves no `proptest-regressions/` directory.
- [ ] 3I7: **Restrict file access** (3D11, 3D8, 10D21; after 3I6). Implement
  [restricted file access](../../design/file-access.md): the feature
  `real-directories` and its `compile_error!`, the warning that every call
  prints without it, the global set of test
  directories with `KNAPSAC_TEST_DIR`, the checks of paths, the read-only
  functions for
  [reading outside the test directories](../../design/file-access.md#reading-outside-the-test-directories),
  and the checks and environment for `git`. Write `TestDir` in `knapsac::testing`, which only
  exists without the feature, as the
  [conventions](../conventions.md#the-crate) describe: it makes its directory
  with `std`, adds it to the set and removes it when dropped, and makes files,
  directories, repositories and bare remotes with one commit, using the `git`
  program with the checks and environment of this step. Take what is still
  useful from the old test support crate in the Git history, such as the check
  for a single name. The package index has no default without the feature;
  16I1 handles `KNAPSAC_INDEX` and adds the fake of its download to
  `knapsac::testing`. Every later step that uses files,
  `git` or `sac2c` goes through these checks. *Done when:* tests show that paths
  outside a test directory are refused, also with `..`, a symbolic link, the
  parent of a new file and a missing directory; that each refused operation
  leaves all files unchanged; that a directory outside the system's temporary
  directory or inside a Git repository is not added; that a remote with
  `https`, `ssh` or a path outside is refused before `git` runs; that the
  read-only functions find a program in a directory of `PATH` outside the test
  directory and list a directory outside it with the name, size and time of
  change of its files, and that nothing else outside is read or written; that the
  program without `KNAPSAC_TEST_DIR` stops with its error; that every call,
  also with `--quiet`, `--help` and `--version`, starts with the warning; and
  that the feature
  with `debug_assertions` does not compile; and that a `TestDir` is in the set
  while it exists and not afterwards, refuses a name that is not a single name,
  and makes a repository and a remote whose root Git finds, also in a
  documentation example that shows its import.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
