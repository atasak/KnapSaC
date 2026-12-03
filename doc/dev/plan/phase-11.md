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
- [x] 3I4: **Known failures in the checks** (3D8; after 3I6). 3I6 removes the code with
  the Clippy and API documentation failures. Fix the formatting that is left, and
  anything else that still fails. Remove Known failures from the
  [all checks](../procedures/all-checks.md) procedure, and the references to
  it. *Done when:* formatting, Clippy and API documentation pass, and all tests
  pass.
- [x] 3I8: **Library for property tests** (3D8; after 3I6). Add `proptest`
  as a development dependency, with one shared configuration that turns off
  its regression files, as the [conventions](../conventions.md#tests) describe.
  *Done when:* a small property test passes, fails if the rule that it tests is
  broken on purpose, and leaves no `proptest-regressions/` directory.
- [x] 3I7: **Restrict file access** (3D11, 3D8, 10D21; after 3I6). Implement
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

- [x] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] 11I1: **Fixes from the full review** (3D11; after 3I7). The fixes R5, R6,
  R8 and R9 of the full review, and the files around the checks:
    - `FileAccessError::GitFailed` gets a message without `git`'s output, and
      keeps the standard error as details that `report` in `main.rs` prints
      indented, in the
      [form of errors](../../design/command-line-interface.md#errors-and-warnings).
      The error of `rename` names both paths.
    - The three tests in `src/testing_test.rs` that use
      `catch_unwind(...).is_err()` check the panic message ("is not a single
      name", "already exists", "is not a relative path"), and
      `a_file_path_with_dot_dot_is_refused_in_a_commit` checks
      `dir.join("escape")`.
    - `add_test_dir` refuses a temporary directory that is `/`, relative, or
      the home directory or one of its parents, as
      [the test directories](../../design/file-access.md#the-test-directories)
      describe.
    - `proptest` with `default-features = false, features = ["std", "bit-set"]`.
    - The formatting check without `--all`, in
      [all checks](../procedures/all-checks.md) and `dev/scripts/all_checks.py`.
    - Stop tracking `.idea/knapsac.iml` and `.idea/modules.xml`, which RustRover
      makes from `Cargo.toml`: uncomment `.idea/modules.xml` and `.idea/*.iml`
      in `.gitignore`, and `git rm --cached` both files.

  *Done when:* tests show that a failed `git` gives one `error:` line with its
  output indented below it, that `rename` names both paths, that each panic test
  fails for another panic, and that a `TMPDIR` of `/`, `.` and the home
  directory is refused; `cargo tree -i tempfile` finds nothing; all checks pass;
  and `git ls-files .idea` lists only `.idea/.gitignore` and `.idea/vcs.xml`.

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
