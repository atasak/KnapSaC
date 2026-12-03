# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

Open points of phase 12's steps. Their small decisions were approved.

- **12I4, exit code 130:** KnapSaC installs no handler for Ctrl-C, so the
  signal stops it, which a shell shows as 130 with nothing printed. Waiting for
  the program while it runs (`knapsac run`, 15I3) needs a handler, which needs
  `libc` or a crate such as `ctrlc`, a dependency for that step to decide.

## Review findings

Findings from the current design check or full review.
