# Phase 14: version resolution

This phase chooses the versions of all dependencies and records them in the lock
file. [Phase 10](../done/phase-10.md) designs it, except for the choice of the crate
for PubGrub, which 14D1 makes.

- [x] **Design steps** (*Steps and phases* in doc/dev/claude.md).

- [x] 14D1: **The PubGrub crate** (10D5, 3D8). Choose the crate that chooses
  versions, and check that it can give the conflict reports of the
  [design](../../design/versions-and-lock-file.md#conflicts), or how KnapSaC
  turns its reports into them. Record the choice in the
  [conventions](../conventions.md). *Done when:* the conventions name the crate
  and why, and 14I1 matches it.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 14I1: **Choosing versions** (10D5, 3D8, 14D1; after 12I2, 13I4). Find the versions
  of a package from its tags, with both forms of tags, and the warnings and
  errors of the design for tags that are not versions of it. Choose one version
  of each package that fits all requirements, the highest first, with Cargo's
  meaning of requirements and pre-releases, and backtracking, with `pubgrub`
  as the [conventions](../conventions.md#the-crate) describe: packages by
  name and source, requirements as sets of known versions, and skipped
  versions, tag errors and locked versions in `choose_version`. Read the
  dependencies of each version from its manifest entry, only for the versions
  that are tried. Apply the rules for sources: the project decides, the
  warning for requirements that are not checked, and two sources for one name
  found in the result. Report conflicts as in the design's examples, with
  KnapSaC's own walk of the `DerivationTree`. *Done when:* tests with local repositories show each
  example of a conflict in the design except module clashes, a choice that needs
  backtracking, a pre-release that is chosen only when required, a skipped
  version without a `KnapSaC.toml` with its warning, a `v<version>` tag of
  another root package skipped without a warning, a `<name>-v<version>` tag
  without its package skipped with a warning, two tags for one version on
  different commits giving the error only when that version is tried, both
  forms on one commit locked with the `<name>-v<version>` tag, a source decided
  by the project, two path dependencies with different `branch` values giving
  the error for another source, and a branch and a `rev` dependency; and
  property tests check that every result fits all requirements.
- [ ] 14I2: **Module clashes between packages** (10D2, 10D5, 10D18, 10D21; after 14I1,
  13I3). After choosing the versions, fail if two packages in one build contain
  a module with the same name, compared without case, with the chains of dependencies and the
  suggestions of the design, and fail if a dependency has no library, with its
  chain. *Done when:* tests show the design's example of a module in two
  packages, including the chains, modules `Fft` and `FFT` in two packages,
  with an error that names both, and a dependency on a package with only an
  executable.
- [ ] 14I4: **Modules that `sac2c` finds** (10D2, 10D5, 10D21; after 14I2). Find the
  modules that `sac2c` finds through `sac2crc`, and the compiler's own modules,
  as the design describes, and fail if a package or the project has a module
  with one of their names, compared without case. List the directories through
  the read-only functions of 3I7. Ask `sac2c -C` also for `VARIANT` and `TREE_DLLEXT`,
  and list trees with and without the variant. *Done when:* tests show the
  error with the file that `sac2c` would load, with a stand-in for `sac2c` that
  prints given settings, also for a tree with the variant, a tree without it,
  and an extension other than `.so`, a module `array` against a tree of
  `Array`, and a module `SacPrelude`;
  and a test that uses the real `sac2c` finds its own modules, or is skipped
  with a clear message if it is not installed.
- [ ] 14I3: **The lock file in practice** (10D5, 10D12, 10D21; after 14I1, 12I4). Check whether the
  lock file still fits, as described in *When the lock file changes*, with the
  `dir` of each package found again from its manifest entry, and choose
  again only then, keeping every locked package that still fits. Add `--locked`
  to the library, which 15I2 adds to the commands, and `knapsac update` with its forms and `--dry-run`, and print each change.
  Accept a moved tag only through `knapsac update <name>`. Take the
  [project lock](../../design/building-and-running.md#the-project-lock) in the
  library before the lock file is read, and before `cache.lock`, and have
  `knapsac update` hold it, also with `--dry-run`. *Done when:* tests
  show that a new version of a dependency does not change the lock file by
  itself, that a changed requirement changes only the packages that no longer
  fit, that an unused package is removed, that a `dir` changed by hand to
  another package of the repository, or to one the root `KnapSaC.toml` does not
  list, makes the lock file not fit, so that it is written again with the right
  `dir` and `--locked` fails, that `--locked` fails instead of
  writing, that `--locked` without a lock file is an error, that
  `knapsac update` and `knapsac update <name>` move to newer
  versions and print the changes, that `--dry-run` writes nothing, that a branch
  only moves with `knapsac update`, that a moved tag gives the design's error
  and is accepted by `knapsac update <name>`, and that checking the lock file
  with every locked version in the cache does not contact the remote, that
  `knapsac update` waits for another process that holds `target/build.lock`
  and prints that it waits, and that it creates `target/` with only
  `build.lock` in a project without one. These
  tests use the library, except those of `knapsac update`.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
