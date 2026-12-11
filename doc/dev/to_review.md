# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

### 16I2: Dependencies from the index

- **Decision about behaviour that the design left open, written into the
  design without you:** which `source` a package gets when one package
  declares it from the index and another with `git` on the same URL. The step
  chose `"index"`, because the index then decides where the package is, and
  added this to the `source` row of the table in `versions-and-lock-file.md`.
  The lock file check therefore accepts a Git declaration for a locked
  `"index"` package on the same URL, and does not fit when a locked `"index"`
  package is no longer declared from the index. Recommendation: keep it.

### 16I8: Fixes to the index

- **Flaky test, not in the step's entry:** in one full `cargo test`, the new
  `waiting_for_the_lock_of_the_index_is_said_once` (`src/index/index_test.rs`)
  found a second `Waiting for another KnapSaC process` line in its output,
  which the step thought came from another test. The step then changed the
  test to check only that no warning is printed. Each test has its own output
  buffer and cache, so a line from another test should not be possible.
  Recommendation: an unplanned-work item to find where the line comes from.

### 16I12: `sac2c` and its standard library from `vendor/` (open, in phase 22)

- **Your build:** once 16I12 is done, the script no longer uses your
  standard library build in `target/stdlib/`. Until then, `all_checks.py`
  uses it. Can it be removed after 16I12?

## Review findings

Findings from the current design check or full review.
