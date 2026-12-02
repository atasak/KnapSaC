# Phase 12: configuration and lock files

This phase reads and writes `KnapSaC.toml` and `KnapSaC.lock`. It has no design
steps or design check, because [phase 10](phase-10.md) designs it. The steps are a
starting point, which phase 10 revises. It adds a *Done when* to each step.

- [ ] 12I1: **The configuration file** (10D3, 3D8; after 3I4, 3I8). Read
  `KnapSaC.toml` into a data model, with `[package]`, `[[library]]`,
  `[[executable]]` and the three kinds of dependencies, and check the rules of
  the [design](../../design/configuration-file.md#general-rules). Return clear
  errors for invalid files, with the line and the field, also for unknown fields.
  Test each example in the design, and add a property test that checks that
  reading what was written changes nothing. Finding a library's modules on disk
  is part of this step. *Done when:* every example and rule in the design has a
  test that passes, including a file for each error.
- [ ] 12I2: **The lock file** (10D5; after 12I1). Read and write
  `KnapSaC.lock`. Writing must never leave a partly written file. Test each
  example in the design, and an unknown format.
- [ ] 12I3: **`knapsac init`** (10D3; after 12I1, 3I7). Make a directory into
  a new project, as the
  [design](../../design/configuration-file.md#knapsac-init) describes: its
  options, the files with and without `--lib`, `git init` and `.gitignore`, the
  question for a directory that is not empty, and the clean-up after a failure.
  Test it in a temporary directory: a new directory with missing parents, an
  empty and a non-empty directory,
  each answer and `--existing`, no terminal, an existing `KnapSaC.toml`, a
  directory inside a Git working tree, an invalid name, and a failed `git init`.
  *Done when:* these tests pass, and `knapsac build` is not needed for them.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
