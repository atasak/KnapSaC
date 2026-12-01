# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

Steps that the user asked to review together: what each one did, what to check,
any decisions, and anything left undone.

- **2I5: Remaining test safety.** Two tests were changed, and none were removed:
    - `test_save_relative` now uses a relative path to a file in its own
      `TestDir`. Before it calls `save`, it checks that the path leads there.
      Afterwards, it checks that the file does not exist.
    - `finds_parent_repository` now expects a message about `package/nested`.
      With `TMPDIR` inside a temporary repository, its setup failed, and so did
      the test, as intended.

  The comments in `src/test_support/src/lib.rs` and the
  [conventions](conventions.md#tests) describe the accepted risk of conditional
  Git settings. **Check** that the description matches your decision. Nothing
  was left undone. All 38 tests passed, and both changed tests also passed on
  their own. Clippy and the API documentation **FAILED** with only the known
  failures.
- **2I6: Incorrect text (not finished).** **Still to do by the user:** remove
  "Read it before running any tests." from the description in
  `.claude/skills/all-checks/SKILL.md`. Everything else is done, and no tests
  were changed or removed. **Check** these choices:
    - *Not run* in [What is implemented](implemented.md) now means that the
      command was not run with the program. Its old meaning, "only read", no
      longer fits `download`, because a documentation test runs
      `Package::download`.
    - The introduction of [Known problems](problems.md) says that problem 2 is
      fixed. Its heading did not change, so the links to it still work.
    - The library has 917 lines after 2I5, including its test files but not
      `src/test_support`. That is close to the thesis's 916 by chance.
    - [Finishing a step](procedures/finish-step.md#the-checks) has new rows for
      the test support crate, and for `Cargo.toml` and `Cargo.lock`.

  The [work instructions](claude.md#tools), the
  [conventions](conventions.md#tests) and
  [unplanned work](unplanned-work.md#workflow) were corrected as planned.

## Review findings

Findings from the current design check or full review.
