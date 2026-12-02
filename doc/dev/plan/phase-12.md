# Phase 12: configuration and lock files

This phase reads and writes `KnapSaC.toml` and `KnapSaC.lock`. It has no design
steps or design check, because [phase 10](phase-10.md) designs it. The steps are a
starting point, which phase 10 revises. It adds a *Done when* to each step.

- [ ] 12I1: **The configuration file** (phase 10; after 3I4, 3I8). Read
  `KnapSaC.toml` into a data model, and return clear errors for invalid files,
  with the line and the field. Test each example in the design, and add a property
  test that checks that reading what was written changes nothing.
- [ ] 12I2: **The lock file** (phase 10; after 12I1). Read and write
  `KnapSaC.lock`. Writing must never leave a partly written file. Test each
  example in the design, and an unknown format.
- [ ] 12I3: **Creating a project** (phase 10; after 12I1, 3I7). The command that
  creates a new project, such as `knapsac new`. Test it in a temporary directory,
  also when the directory or the files already exist.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
