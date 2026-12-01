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

## Review findings

Findings from the current design check or full review.
