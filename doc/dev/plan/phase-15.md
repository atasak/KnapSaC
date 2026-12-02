# Phase 15: building and running

This phase builds dependencies in the central cache and projects in their own
directory, by calling `sac2c`. It has no design steps or design check, because
[phase 10](phase-10.md) designs it. The steps are a starting point, which phase
10 revises. It adds a *Done when* to each step. Tests that need `sac2c` must be
skipped with a clear message if it is not installed.

- [ ] 15I1: **Building a dependency** (phase 10; after 13I3, 14I2). Build one
  version of a package in the cache, with the builds of its own dependencies.
  Reuse a build that already exists. Test a failed build, which must leave no
  entry behind.
- [ ] 15I2: **`knapsac build`** (phase 10; after 15I1, 14I3). Build the project,
  and pass the locations of its dependencies to `sac2c`. Test that `sac2c` uses
  the dependencies' modules and libraries, and not other modules with the same
  name that `sac2crc` would find.
- [ ] 15I3: **`knapsac run`** (phase 10; after 15I2). Build and run an
  executable, so that it finds the libraries of its dependencies.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
