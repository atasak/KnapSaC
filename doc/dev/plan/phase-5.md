# Phase 5: packages

This phase adds packages, from creating them to downloading them.

Run the program and test Git operations **only with temporary local
repositories**, including local remotes. Put them and the registry in a new
directory **outside every repository**, made with `mktemp -d` in `$TMPDIR`.
Before each run, check which repository root Git finds, and set the registry
path explicitly. These rules are permanent. The details are under
[Tests](../claude.md#tests) in the work instructions. Automated tests follow the
[conventions](../conventions.md#tests).

Check the result of every `git` and compiler command. Commit only the intended
files, and never change existing commits or push to an unexpected remote. **Do
not port `Registry::publish` or `Registry::upload` from
`module_deps_refactor_2` as they are.** See
[their problems](../problems.md#git-and-data-safety).

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

Points for the design steps:

- **Identity and versions.** What is a package's identifier, and when does it
  change? How are versions chosen, tagged and referenced? See the
  [gaps](../../design/packages-and-versioning.md#identity-and-versions).
- **The manifest.** What does it contain? See the
  [gaps](../../design/packages-and-versioning.md#git-and-the-manifest).
- **Errors.** What happens after an error in each operation? See the
  [gaps](../../design/packages-and-versioning.md#gaps-and-contradictions).
- **Download directories** (R8). Do their names still need `nanoid`? The old code
  used version 0.4.0, and 4I5 may have removed it. If it is still needed, using
  version 0.5.0 or newer becomes its own step. That step reads the release notes
  and checks the format of the identifiers.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 5I1: **Create packages** (this phase's design; after 3I2, 3I3, 4I1, 4I2).
  Implement [`package create`](../../design/packages-and-versioning.md#create).
  Check everything before changing files or the registry. Handle executables,
  duplicate identifiers and existing output directories. Update only dependencies
  on the exact modules being moved.
- [ ] 5I2: **Manifest** (3D4, this phase's design; after 2I2, 3I1, 3I2). Write and
  import the [manifest](../../design/packages-and-versioning.md#manifest).
  Include dependencies, and do not overwrite files that belong to other tools.
- [ ] 5I3: **Build modules** (after 5I1). Use the
  [`language` fields](../../design/packages-and-versioning.md#building-modules),
  and report failed builds.
- [ ] 5I4: **Dependencies on package modules** (3D4; after 4I2, 4I3, 4I4,
  5I1). Support
  [finding their output locations](../../design/dependency-resolution.md#finding-the-output-location).
  Add `add package-module` with a version. Extend `get`, `has by-source`,
  `search` and the `dependencies` commands to package modules where the design
  requires it. Test several installed versions, and the rule that package modules
  depend only on package modules.
- [ ] 5I5: **Publish versions** (this phase's design; after 5I1, 5I2). Implement
  [`package publish`](../../design/packages-and-versioning.md#publish). If any
  step fails, do not report success or save a version that was not published.
  Test existing staged changes, existing tags, and failed commits and tags.
- [ ] 5I6: **Upload packages** (this phase's design; after 5I5). Implement
  [`package upload`](../../design/packages-and-versioning.md#upload). Check the
  remote, the tag and the final manifest before pushing. Test existing remotes
  and failed pushes.
- [ ] 5I7: **Download packages** (this phase's design; after 5I2, 5I3, 5I4,
  5I5). Implement
  [`package download`](../../design/packages-and-versioning.md#download) for a
  specific version. Import the manifest, build the modules, and register the
  package only after everything succeeds. Clean up after errors.
- [ ] 5I8: **The whole process** (after 5I4, 5I5, 5I6, 5I7). Test creating,
  publishing, uploading and downloading a package using a local remote. Then use
  one of its modules as a dependency.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
