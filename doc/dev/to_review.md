# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

Steps that the user asked to review together: what each one did, what to check,
any decisions, and anything left undone.

- **1I7: Safe program and Git tests.** The rules are under *Tests* and
  *Temporary files* in the [work instructions](claude.md#tests), and at the start
  of [phase 5](plan/phase-5.md). Only documents changed. No tests were changed,
  removed or run, and the new commands were not tried.
    - **Check:** the commands for the repository check. For a bare repository,
      which has no working directory, the rule uses `--absolute-git-dir`.
    - **Decision:** the [code conventions](conventions.md#tests) now have the
      same rules for automated tests. These do not have to use the `mktemp`
      command, but check the repository root themselves. 2I1 has to follow this.

## Review findings

Findings from the current design check or full review.
