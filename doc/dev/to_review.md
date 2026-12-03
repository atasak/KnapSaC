# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

- **13I9, module layout.** The library's modules are in `src/file_access/`,
  `src/manifest/`, `src/project/`, `src/commands/` and `src/testing/`, moved
  with `git mv`; only `lib.rs`, `main.rs`, `output.rs` and `sac2c.rs` (and
  their test files) are left directly in `src/`. The new section *The modules*
  in the conventions gives the layers, and the glossary has *Manifest*. The
  same 224 unit tests, 3 tests of `main.rs`, 24 tests in `tests/` and 15
  documentation tests pass; only their paths changed. Check: `git diff -M
  HEAD~1 --stat`, the new `src/*/mod.rs`, and the conventions' section.
  Small decisions:
    - *`file_access::git`* holds `check_remote` and its `local_remote_path`,
      the two lists of variables, `git_command`, `run_git`, `git_failed` and
      `repository_root`, unchanged. It uses the private `test_dirs`,
      `checked` and `check_path` of its parent. `FileAccessError`, with
      `GitMissing` and `GitFailed`, stays in `file_access` until 13I2.
    - *Tests of `git.rs`* moved from `file_access_test.rs` into a new
      `file_access/git_test.rs`, following "tests of `foo.rs` in
      `foo_test.rs`": the six tests of remotes, the configuration, the
      repository root, a failed command and the repository variables, without
      changes. They share `Outside` and `assert_outside` of
      `file_access_test.rs`, which are now `pub(super)` (also `Outside`'s
      `path`, `new` and `join`).
    - *Tests of a `mod.rs`* are in `<dir>/<dir>_test.rs`, such as
      `project/project_test.rs`, rather than `mod_test.rs`. This is added to
      the test convention.
    - *`testing::proptest_config`* is `#[cfg(test)] pub(crate)`; its path in
      every `proptest!` block and in the conventions is
      `crate::testing::proptest_config::config()`. The module comment of
      `testing` names it without a link, because the link would be broken in
      `cargo doc`.
    - *`toml_reading`* is a private module of `manifest`, and its three
      functions are `pub(super)` instead of `pub(crate)`.
    - *`lib.rs`* writes the paths in `Error` in full, such as
      `manifest::configuration::ConfigurationError`, without a private `use`,
      which would make `crate::configuration` work again inside the crate.
      Its module comment lists the layers.
    - *Where `sac2c` and `testing` go in the layers:* `sac2c` is an area, after
      `project`, and `testing` is outside the layers, since only tests use it.
    - *A documentation link to a later layer* is kept: the module comment of
      `manifest::configuration` links to `project::library::find_modules`.
      The code of every module uses only earlier layers.
    - *Module comments* for the new `manifest/mod.rs` and `commands/mod.rs`,
      and a line in those of `project` and `file_access` on their submodules.
    - *The glossary* defines *Manifest* as `KnapSaC.toml`, as in a manifest
      entry, and says that `knapsac::manifest` also reads `KnapSaC.lock`.

## Review findings

Findings from the current design check or full review.
