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
- **12I3, `--verbose`** shows `git init`, but not the
  `git rev-parse --show-toplevel` that `file_access::repository_root` runs to
  look for a working tree, because that function has no `Output`. The design
  says that `--verbose` shows every call of `git`. Recommend: give
  `repository_root` the `Output` in the step that next changes it, or now in a
  small step.
- **12I3, a broken `.git`:** a `.git` file that points nowhere, a bare
  repository or a `.git` directory as `--path` make `git rev-parse` fail with
  another error than "not a git repository", so `init` stops with that `git`
  error before it changes anything. That seems right, but the design does not
  say it.

## Review findings

Findings from the current design check or full review.
