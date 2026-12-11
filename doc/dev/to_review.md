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

## Review findings

Findings from the current design check or full review.
