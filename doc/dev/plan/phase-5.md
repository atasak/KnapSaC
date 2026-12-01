# Phase 5: local packages

This phase adds packages that are made and used on one machine. It includes the
configuration file, the lock file and the first backend.
[Phase 8](phase-8.md) adds uploading and downloading. Before that, tests use
package versions that they make locally.

"Publish" has the meaning from the thesis: making a version locally, without
sending anything to a remote.

Run the program and test Git operations **only with temporary local
repositories**. Put them and the registry in a new directory **outside every
repository**, made with `mktemp -d` in `$TMPDIR`. Before each run, check which
repository root Git finds, and set the registry path explicitly. These rules are
permanent. The details are under [Tests](../claude.md#tests) in the work
instructions. Automated tests follow the [conventions](../conventions.md#tests).

Check the result of every `git` and compiler command. Commit only the intended
files, and never change existing commits. **Avoid the problems of
`Registry::package` and `Registry::publish`** in
[the refactor branch](../problems.md#problems-in-module_deps_refactor_2).

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

Points for the design steps:

- **Identity and versions.** What is a package's identifier, and when does it
  change? Keep it separate from the download location, so that a
  [package index](../../design/limitations-and-future-work.md#long-term-direction)
  can be added later. How are versions chosen, tagged and referenced? See the
  [gaps](../../design/packages-and-versioning.md#identity-and-versions).
- **The registry for packages** (3D4). How are packages, their modules and the
  dependencies of those modules stored? How are identifiers, versions, exact
  source code, the locations of dependencies, and
  [several builds](../../design/dependency-resolution.md#dependencies-of-packages)
  of one version stored? The format from the thesis is only a starting point.
  Change the format version if needed. Old registries do not have to be converted
  before the first release. They give a clear error, and are never overwritten.
  Needed for 5I9. See the
  [gaps](../../design/registry-format.md#gaps-and-contradictions).
- **Exact source code.** What identifies the exact source code of a version, for
  example a Git commit? The lock file needs this. Needed for 5I2 and 5I5, and for
  detecting changes in [phase 8](phase-8.md). See
  [Reproducibility](../../design/dependency-resolution.md#reproducibility).
- **Dependencies of packages.** How does a developer choose another version for
  their project? How are conflicts detected, what does the backend say about them,
  and how are separate builds made and stored? How is a project found, and what
  happens for a file without one? How does KnapSaC know that a version is
  published? Can a maintainer only choose package modules for the next version?
  What happens in cycles? Add steps and tests for these
  [rules](../../design/dependency-resolution.md#dependencies-of-packages), using
  package versions that are made locally.
- **The configuration file and the lock file.** They replace the manifest.
  What are their names, formats and contents, and how does this change each
  package operation? The configuration file lists the package's modules. Where is
  the location of each dependency stored? Start small, but leave room for
  executables, build modes and compiler flags. KnapSaC must keep everything that
  people wrote. See the
  [design](../../design/packages-and-versioning.md#manifest) and the
  [gaps](../../design/packages-and-versioning.md#git-and-the-manifest). Revise
  5I2, and every later step that uses these files, also in phase 8.
- **Building with a backend** (3D8). Which parts of building packages belong in
  the [backend](../../design/compiler-integration.md#backends) for SaC? Are the
  `language` fields still needed? How does `sac2c` build package modules? Start
  with the trait and a SaC backend that is compiled in. Only add the calls that
  are needed. [Phase 9](phase-9.md) loads backends as dynamic libraries. Needed
  for 5I3 and 5I10.
- **Errors.** What happens after an error in each operation? See the
  [gaps](../../design/packages-and-versioning.md#gaps-and-contradictions).

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 5I9: **Package storage** (this phase's design; after 3I1, 3I2, 3I3, 3I7).
  Add packages to the data model, the registry format, its storage and its rules.
  Test each example in the design, every rule for packages, unknown formats, and
  package paths in subdirectories. Test loading a registry that contains a
  package, and saving and loading again after adding and after removing one (R4).
  Test entries with the same identifier or file (problem 5). A missing package
  must not stop other operations (problem 3).
- [ ] 5I1: **Create packages** (this phase's design; after 3I2, 3I3, 3I7, 4I1,
  4I2, 5I9). Implement
  [`package create`](../../design/packages-and-versioning.md#create). Check
  everything before changing files or the registry. Handle executables, duplicate
  identifiers and existing output directories. Update only dependencies on the
  exact modules being moved. Also test a directory that is not a repository but
  is inside one (R1). Nothing may change in the parent repository.
- [ ] 5I2: **Configuration file and lock file** (this phase's design; after 3I2,
  3I7, 5I9). Read and write both files. Keep everything that people wrote in the
  configuration file. Never overwrite a file that belongs to another tool or is
  not valid (problem 1). Test new files, existing files, files from other tools,
  failed saves, and a directory that is not a repository but is inside one (R1).
  In that last case, nothing may change in the parent repository.
- [ ] 5I10: **The SaC backend** (3D8, this phase's design; after 3I6, 3I7). Add
  the trait for backends, and a SaC backend that is compiled in. The core only
  uses the trait. Test the core with a simple test backend.
- [ ] 5I3: **Build modules** (this phase's design; after 3I7, 5I1, 5I2, 5I10).
  Build them with the backend, and report failed builds. Give each combination of
  versions its own output location. Test two builds of one version with different
  dependencies.
- [ ] 5I4: **Dependencies on package modules** (this phase's design; after 4I2,
  4I3, 4I4, 5I1, 5I9). Support
  [finding their output locations](../../design/dependency-resolution.md#finding-the-output-location).
  Extend `resolve` and the other commands to package modules where the design
  requires it. Search results must show the right information about each package
  (problem 7). Test several installed versions, and the rule that package modules
  depend only on package modules. Avoid problems 9, 15 and 16 of the
  [refactor branch](../problems.md#problems-in-module_deps_refactor_2).
- [ ] 5I5: **Publish versions** (this phase's design; after 3I7, 5I1, 5I2).
  Implement
  [`package publish`](../../design/packages-and-versioning.md#publish), and record
  the exact source code as designed. If any step fails, do not report success or
  save a version that was not published. Test existing staged changes, existing
  tags, and failed commits and tags.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
