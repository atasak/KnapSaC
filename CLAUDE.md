# KnapSaC

At the start of every session:

1. Read `doc/dev/claude.md`, the work instructions.
2. Take the first phase in the implementation plan's list in
   `doc/SUMMARY.md`, and its first open step, with any note under it. Of the
   rest of the phase file, read only what that step builds on.

**Do not run `cargo test` until step 2I1 allows it.** The existing tests can
overwrite and delete files outside the project (*Tests* in
`doc/dev/claude.md`).
