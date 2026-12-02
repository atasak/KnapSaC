# Phase 14: version resolution

This phase chooses the versions of all dependencies and records them in the lock
file. It has no design steps or design check, because [phase 10](phase-10.md)
designs it. The steps are a starting point, which phase 10 revises. It adds a
*Done when* to each step.

- [ ] 14I1: **Choosing versions** (phase 10; after 12I2, 13I2). Choose one version
  of each package that fits all requirements, with Cargo's meaning of version
  requirements. Report a conflict clearly, with the packages that cause it. Add
  property tests that check that every result fits all requirements.
- [ ] 14I2: **Module names** (phase 10; after 14I1, 13I3). Fail with a clear error
  if two packages in one build contain a module with the same name, or if a
  package contains one of the compiler's own modules.
- [ ] 14I3: **The lock file in practice** (phase 10; after 14I1). Use the
  versions in the lock file when they still fit, and only change them when the
  design says so. Add `knapsac update`. Test that a new version of a dependency
  does not change the lock file by itself.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
