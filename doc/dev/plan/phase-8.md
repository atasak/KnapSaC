# Phase 8: sharing packages

This phase adds uploading packages, and downloading them with their dependencies.
It ends with using package modules in SaC. It builds on the local packages from
[phase 5](phase-5.md).

Run the program and test Git operations **only with temporary local
repositories**, including local remotes. Put them and the registry in a new
directory **outside every repository**, made with `mktemp -d` in `$TMPDIR`.
Before each run, check which repository root Git finds, and set the registry
path explicitly. These rules are permanent. The details are under
[Tests](../claude.md#tests) in the work instructions. Automated tests follow the
[conventions](../conventions.md#tests).

Check the result of every `git` and compiler command. Never change existing
commits or push to an unexpected remote. **Avoid the problems of
`Registry::upload`** in [the refactor branch](../problems.md#git-and-data-safety).

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

Points for the design steps:

- **Changed source code.** How does KnapSaC use the recorded source code from
  phase 5 to detect changes in downloads, such as a tag that was moved? What can
  the user do then? It cannot detect changes from before the source code was
  recorded. Needed for 5I6 and 5I7. See
  [Reproducibility](../../design/dependency-resolution.md#reproducibility).
- **Downloading dependencies.** What about cycles, packages that are already
  installed, and dependencies that were installed before the download failed? See
  [Download](../../design/packages-and-versioning.md#download) and its
  [gaps](../../design/packages-and-versioning.md#creating-downloading-and-building).
  Needed for 5I7. Split it if needed.
- **Remotes** (R6). Which types of URL are allowed? Enable HTTPS in `git2` if it is
  used for downloads, because it is off by default since 0.21.0. Ask the user
  whether SSH is needed. Ask the user before any test over HTTPS, because it
  needs the network. Also cover changed remotes and several remotes, so that the
  new code avoids
  [problem 6](../problems.md#6-remote-urls-can-be-lost-or-cause-duplicate-packages).
  If downloads need a new version of a dependency, or a new feature of one, add a
  step for it. Needed for 5I6 and 5I7.
- **Download directories.** How are their names chosen? If this needs a library
  such as `nanoid`, adding it becomes its own step.
- **Errors.** What happens after an error when uploading or downloading? See the
  [gaps](../../design/packages-and-versioning.md#gaps-and-contradictions).

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 5I6: **Upload packages** (this phase's design; after 3I7, 5I5). Implement
  [`package upload`](../../design/packages-and-versioning.md#upload). Check the
  remote, the tag, the configuration file and the lock file before pushing. Test
  existing remotes, remote URLs (problem 6) and failed pushes.
- [ ] 5I7: **Download packages** (this phase's design; after 3I7, 5I2, 5I3, 5I4,
  5I5). Implement
  [`package download`](../../design/packages-and-versioning.md#download) for a
  specific version, with all its dependencies. Read the configuration file and
  lock file without changing them (problem 1). Build the dependencies first, and
  register the package only after everything succeeds. Clean up after errors
  (problem 8). Test dependencies of dependencies, failed clones, the stored remote
  URL (R4), and a tag that was moved after its source code was recorded.
- [ ] 5I8: **The whole process** (after 5I4, 5I5, 5I6, 5I7). Test creating,
  publishing, uploading and downloading a package using a local remote. Include a
  dependency of a dependency. Then use one of its modules as a dependency.
- [ ] 6I3: **SaC with package modules** (after 5I8, 6I2, 6I4). Test SaC with
  package modules.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
