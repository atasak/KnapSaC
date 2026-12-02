# Phase 14: version resolution

This phase chooses the versions of all dependencies and records them in the lock
file. It has no design steps or design check, because [phase 10](phase-10.md)
designs it. The steps are a starting point, which phase 10 revises. It adds a
*Done when* to each step.

- [ ] 14I1: **Choosing versions** (10D5, 3D8; after 12I2, 13I4). Find the versions
  of a package from its tags, with both forms of tags, and the warnings and
  errors of the design for tags that are not versions of it. Choose one version
  of each package that fits all requirements, the highest first, with Cargo's
  meaning of requirements and pre-releases, and backtracking. Read the
  dependencies of each version from its manifest entry, only for the versions
  that are tried. Apply the rules for sources: the project decides, and the
  warning for requirements that are not checked. Report conflicts as in the
  design's examples. *Done when:* tests with local repositories show each
  example of a conflict in the design except module clashes, a choice that needs
  backtracking, a pre-release that is chosen only when required, a skipped
  version without a `KnapSaC.toml`, two tags for one version, a source decided
  by the project, and a branch and a `rev` dependency; and property tests check
  that every result fits all requirements.
- [ ] 14I2: **Module clashes between packages** (10D2, 10D5; after 14I1, 13I3).
  After choosing the versions, fail if two packages in one build contain a
  module with the same name, with the chains of dependencies and the
  suggestions of the design. *Done when:* tests show the design's example of a
  module in two packages, including the chains.
- [ ] 14I4: **Modules that `sac2c` finds** (10D2, 10D5; after 14I2). Find the
  modules that `sac2c` finds through `sac2crc`, and the compiler's own modules,
  as the design describes, and fail if a package or the project has a module
  with one of their names. *Done when:* tests show the error with the file that
  `sac2c` would load, with a stand-in for `sac2c` that prints given settings;
  and a test that uses the real `sac2c` finds its own modules, or is skipped
  with a clear message if it is not installed.
- [ ] 14I3: **The lock file in practice** (10D5; after 14I1). Check whether the
  lock file still fits, as described in *When the lock file changes*, and choose
  again only then, keeping every locked package that still fits. Add `--locked`
  and `knapsac update` with its forms and `--dry-run`, and print each change.
  Accept a moved tag only through `knapsac update <name>`. *Done when:* tests
  show that a new version of a dependency does not change the lock file by
  itself, that a changed requirement changes only the packages that no longer
  fit, that an unused package is removed, that `--locked` fails instead of
  writing, that `knapsac update` and `knapsac update <name>` move to newer
  versions and print the changes, that `--dry-run` writes nothing, that a branch
  only moves with `knapsac update`, that a moved tag gives the design's error
  and is accepted by `knapsac update <name>`, and that a build with every locked
  version in the cache does not contact the remote.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
