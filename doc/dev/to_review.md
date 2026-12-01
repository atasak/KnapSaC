# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

Steps that the user asked to review together: what each one did, what to check,
any decisions, and anything left undone.

## Review findings

Findings from the current design check or full review.

These are from the full review of phase 2, which covers the commits after
`0c9cb9c` up to `2746651`. *Manual code review* had no items. Unless a finding
says otherwise, it was confirmed by reading the code or text. The failure cases
were not run.

- **R1: `test_save_relative` depends on the code it tests to stay safe.** In
  `src/lib/src/registry_test.rs`, it saves to `./registry.json`, without a
  `TestDir`. Cargo runs it in `src/lib/`. `save` now refuses the path before it
  writes. If a change to `save`, such as 3I2, removes that check or moves it
  after the write, the test creates or replaces `src/lib/registry.json` before
  it fails. The path is a fixed name in a shared directory, so 2I1's "no test
  uses a shared path" is not strictly met. *To check:* imagine `save` without
  its `is_relative` check.
  **Recommendation (phase 2):** use a relative path to a file in a new
  `TestDir`: enough `..` parts to reach the root, followed by the directory's
  path. Also check that the file does not exist afterwards. Do not change the
  current directory, because tests run in parallel.
- **R2: `finds_parent_repository` can pass because its setup fails.** In
  `src/test_support/src/lib_test.rs`, it only expects "is in the repository".
  `TestDir::new` and `init` can give the same message. If `TMPDIR` is inside a
  repository, `TestDir::new` panics and the test passes without reaching its own
  check. *To check:* compare the expected text with the calls to
  `assert_no_repository` in `lib.rs`.
  **Recommendation (phase 2):** expect text that includes `package/nested`,
  which only the last check can give.
- **R3: `test_save_directory` does not test a directory.** Its directory is
  called `registry`. `save` refuses it only because it has no extension, so a
  missing path would give the same result. For a directory called
  `registry.json`, the `unwrap` after `write` in `save` would panic. *To check:*
  read `save` in `src/lib/src/registry.rs`.
  **Recommendation:** in phase 2, make this a test for a missing path without an
  extension, and check that nothing is created. Add the directory case to
  problem 8 and to the tests in 3I2, and to 2I4 if 3D3 keeps the current
  commands. Do not fix the code now.
- **R4: No test checks that `add` and `remove` save the registry.** They only
  check the object in memory. All 38 tests would still pass without
  `self.save()` in `Registry::add` or `Registry::remove`. No test loads a
  registry that contains a package, saves after loading, checks a stored remote
  URL, uses a subdirectory, makes a clone fail, or uses
  `get_module_by_location`. *Test coverage* in
  [What is implemented](implemented.md#test-coverage) does not list these gaps.
  *To check:* search the tests for `Registry::load` and `remote_location`.
  **Recommendation:** in phase 2, add a test that initializes and loads a
  registry, adds a package, reloads and checks it, then removes the package and
  reloads again. Create the package from a subdirectory of a repository with a
  known remote URL. The URL is only stored, never contacted. List the other gaps
  in *Test coverage*, and add failed clones to 3I5.
- **R5: Agreed work for phase 3 is not in its plan.** *For the design of phase
  3* in [unplanned work](unplanned-work.md#for-the-design-of-phase-3) contains
  the agreed work to restrict file access. It must come before 2I2 and every
  other step that changes how files are written. It also contains the question
  about file extensions, for 3D6. Phase 3 mentions neither, and its *Design
  steps* item is already ticked. Nothing sends a later session there. 2I2 only
  depends on 3D3 and 2I1, so it could be done too early. *To check:* search
  `phase-3.md` for "Restrict" and "extension".
  **Recommendation (plan):** after this review, add a design step and an
  implementation step to phase 3. Make 2I2 and the other steps that write files
  depend on the implementation step, and decide the order with 3I4 and 3I5. Link
  the design step with 3D5, 3D6 and 3D8. Add the extension question to 3D6, and
  remove both points from unplanned work.
- **R6: Some text still refers to the ban on tests.** *Tools* in the
  [work instructions](claude.md#tools) mentions "test and Git rules" in the
  settings, with `cargo +stable test` as an example. Those test rules are gone.
  [Unplanned work](unplanned-work.md#workflow) still waits for 2I1 before a phase
  can run unattended, and says that the link check "does not need `cargo test`".
  The `all-checks` skill says "Read it before running any tests", but
  [finishing a step](procedures/finish-step.md#the-checks) does not require
  that. It is only suspected that the ban is the reason for the last two. *To
  check:* compare the text with `.claude/settings.json`.
  **Recommendation (phase 2):** name only the Git rules, with a Git example, and
  remove the condition about 2I1. Keep the rules for running the program and
  testing Git. Remove the sentence from the skill, which the user must edit
  because it is read-only in the sandbox. Ask whether the link check should
  still have a Python test.
- **R7: 3I5 does not cover everything that the `git2` update affects.** Both
  `src/lib` and `src/test_support` now use `git2` 0.14, but 3I5 does not mention
  the second one. Updating only one is expected to fail, because two versions of
  `libgit2-sys` would link the same library. This was not run. `changes_clone`
  was checked against libgit2 1.4.5. It could still pass its tests if a newer
  version uses other settings to choose locations, but no such setting is known.
  According to the changelog, many functions in 0.21.0 that return text now
  return a `Result`. *To check:* compare 3I5 with both `Cargo.toml` files and the
  `git2` changelog. CVE-2023-22742 does not need to be added: its advisory,
  RUSTSEC-2023-0003, lists `libgit2-sys` 0.13.5 as fixed, which is the locked
  version.
  **Recommendation (plan, 3I5):** update both packages together, and handle the
  changed return types without hiding errors. Before the first clone test, check
  in the new libgit2 how it finds repositories, and which settings change where
  a clone reads or writes. Check whether the exception in the
  [conventions](conventions.md#tests) is still needed. Add this to *Done when*.
- **R8: The check before a clone can miss conditional Git settings.** `remote()`
  in `src/test_support/src/lib.rs` checks the settings of the bare remote, but
  the clone is another repository. libgit2 compares `includeIf` conditions with
  each repository's own Git directory and `HEAD`. For example, `gitdir:**/.git`
  matches the clone but not the remote. If the included file has `insteadOf`,
  the clone could use another location, including the network. With
  `core.worktree`, it could write outside the `TestDir`. This needs unusual
  settings, so the risk is low. The conditions were confirmed in libgit2 1.4.5's
  `config_file.c`. The effect on a clone was not tried, and the user's settings
  were not read. *To check:* read `do_match_gitdir` and
  `conditional_match_onbranch` there.
  **Recommendation (phase 2):** accept the risk, and describe this limit in the
  code comment and in the exception in the conventions. Also checking a
  temporary non-bare repository would only reduce the gap. Closing it would need
  control over where libgit2 looks for settings, which needs `unsafe` code in
  `git2` 0.14.4. Reconsider this in 3I5.
- **R9: No test shows that unsafe Git settings are refused.** The test only
  calls the private `changes_clone`, with names already in lower case. All tests
  would still pass, with normal settings, if `assert_safe_to_clone` did nothing.
  Testing a private function also differs from the
  [conventions](conventions.md#tests). Nothing tests a wrong root in
  `assert_repository_root` either. *To check:* compare `lib_test.rs` with
  `assert_safe_to_clone`.
  **Recommendation (phase 2):** make `assert_safe_to_clone` `pub(crate)`. Test
  it with a configuration file in a `TestDir`, opened with `Config::open`.
  Include a safe setting, one without a value, a mixed-case `insteadOf`, and
  `core.worktree`. Check for the exact setting in each error. Replace the test
  of `changes_clone`, and add one for a wrong repository root.
- **R10: Four small errors in the documentation.** *To check:* compare the pages
  with the code and with each other. **Recommendation (phase 2):** correct each
  one as follows:
    - The [README](README.md#lines-of-code) gives 940 lines as the library's
      current size. It is now 904, including its test files. `src/test_support`
      has another 265. Update the figure before the wrap-up, after the other
      changes, and say that it leaves out `src/test_support`.
    - [What is implemented](implemented.md#commands) says that `download` was
      "Not run", which is defined as only read. The command was not run, but a
      documentation test runs `Package::download`. Say both.
    - Problem 2 is fixed, but is under *Confirmed defects* "in the current
      code". Keep its number, and mark it as fixed in its heading or mention
      fixed problems in the introduction. If the heading changes, update the
      links to it.
    - "Test package" means the KnapSaC package from the audit in the README, but
      `src/test_support` on other pages. Call the second one the "test support
      crate".
- **R11: The checks for a step can miss the users of the test package.**
  [Finishing a step](procedures/finish-step.md#the-checks) only requires tests of
  the changed modules, and documentation tests of the changed crate. A change to
  `src/test_support` can therefore skip the library's tests that use it.
  Changes to only `Cargo.toml` or `Cargo.lock` are not in the table. *To check:*
  apply the table to a change in `src/test_support/src/lib.rs`.
  **Recommendation (phase 2):** require `cargo test --workspace` when the test
  package, a Cargo manifest or the lock file changes. For the last two, also
  require the build and Clippy.
- **R12: Small weaknesses in the examples and the repository check.** *To
  check:* read the examples in `package.rs` and `registry.rs`, and
  `Repository::discover` in `git2` 0.14.4.
  **Recommendation:** handle each one as follows:
    - Examples show `TestDir`, but hide its import. The crate is not published,
      so readers cannot tell where it comes from. In phase 2, show the import.
    - The example for `Package::create` only checks that it does not panic. In
      phase 2, also check the package's root with `strip_prefix`.
    - `Repository::discover` finds **and opens** a repository.
      `assert_no_repository` treats every `NotFound` as "no repository". From
      reading, a parent repository that cannot be opened could give the same
      error, for example if its `core.worktree` is missing. This was not run.
      KnapSaC uses the same function, so it cannot open that parent either. In
      phase 2, describe this limit in the comment. In 3I5, use a function that
      only finds the path, if there is one.
- **R13: Three checks fail, all with known failures.** Formatting, Clippy and API
  documentation **FAILED**. Links, the hook's tests, the book, the build and all
  tests passed. The formatting differences are in five files that phase 2 did
  not change. Clippy reports the two known errors in `src/lib/src/utils.rs`,
  which is also unchanged. Without `-D warnings`, it reports nothing else. The
  API documentation fails on the link to `Package` in `src/lib/src/module.rs`,
  which was already wrong at `0c9cb9c`, and on the unchanged
  `src/tool/src/options.rs`. *To check:* read the logs in
  `target/claude/all-checks/`, and compare the files with `0c9cb9c`.
  **Recommendation:** no new step, because 3I4 fixes these.

**Dependency updates:** there are no compatible updates. The newer incompatible
versions of `git2`, `clap` and `nanoid` are already in 3I5, 4I6 and
[phase 5](plan/phase-5.md). Only 3I5 needs a change (R7). The changelogs of
`git2` and `nanoid` were read. Only part of `clap`'s was read word for word, so
4I6 must still read its release notes.
