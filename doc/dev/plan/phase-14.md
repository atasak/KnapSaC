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
- [x] 14D2: **Findings of the design check** (10D5, 14D1). Settle in the
  design and the [conventions](../conventions.md#the-crate) what the design
  check found:
  a release with a path, `branch` or `rev` dependency is not valid and is
  skipped with a warning;
  how the project, path dependencies and branch or `rev` dependencies are
  packages in `pubgrub` (their version, requirements on them as every version,
  where the warning for unchecked requirements is collected, and how the
  project's source replaces a declared one);
  a dependency on the project's own name is the project, with its requirement
  not checked and a warning;
  `knapsac update <name>` offers only the locked version of every other
  package, and its error names the packages of the conflict; when choosing
  again, a locked tag that moved or is gone gives the error of a moved or
  missing tag unless `knapsac update` names the package or names none; a name
  that is not in the build is an error;
  an error for a requirement that no known version fits, with the known
  versions, and a note when every fitting version was skipped;
  each warning about a tag once per command;
  versions found not to be the package are left out of printed ranges;
  how `TREEPATH` and `SAC_TREE_PATH` are split (on `:`, without empty and
  relative entries) and that missing directories are skipped; that the values
  of `sac2c -C` that become parts of paths are refused with `/` or `..`;
  that the lock file fits only if each package's `dependencies` match its
  `KnapSaC.toml`;
  and that module clashes are checked on every build, also when the lock file
  fits. *Done when:* the pages describe these, and 14I1 to 14I4 match them.

- [x] **Design check** (*Procedures* in doc/dev/claude.md).

- [x] 14I1: **Choosing versions** (10D5, 3D8, 14D1, 14D2; after 12I2, 13I4). Find the versions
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
  KnapSaC's own walk of the `DerivationTree`. Until [phase 16](phase-16.md), a
  dependency from the index is an error that says the index is not supported
  yet. *Done when:* tests with local repositories show each
  example of a conflict in the design except module clashes, with two Git URLs
  instead of the index in the first example of another source (16I2 tests the
  index), a requirement that no known version fits, also with every fitting
  version skipped, a choice that needs
  backtracking, a pre-release that is chosen only when required, a skipped
  version without a `KnapSaC.toml` with its warning, a `v<version>` tag of
  another root package skipped without a warning, a `<name>-v<version>` tag
  without its package skipped with a warning, two tags for one version on
  different commits giving the error only when that version is tried, both
  forms on one commit locked with the `<name>-v<version>` tag, a source decided
  by the project, two path dependencies with different `branch` values giving
  the error for another source, a branch and a `rev` dependency, a release with
  a path dependency skipped with its warning, a branch dependency whose
  `KnapSaC.toml` has a path dependency giving its error, a skipped tag warned
  about once when the choice backtracks, a skipped version left out of a
  printed range, the warning for an unchecked requirement only for a version
  in the result, and a dependency of a Git package back on the project with
  its warning; and
  property tests check that every result fits all requirements.
  The step is split into three parts, because it is too large for one
  session:
  - [x] 14I5: **Versions from tags** (10D5, 14D2; after 13I4). Find the
    versions of a Git package from its tags, with both forms of tags, and
    find a version that is tried through its manifest entry, with the
    warnings and errors of the design for tags that are not versions of it,
    each tag warned about once per command, and skipped versions remembered
    for the whole command. *Done when:* tests with local repositories show a
    skipped version without a `KnapSaC.toml` with its warning, a
    `v<version>` tag of another root package skipped without a warning, a
    `<name>-v<version>` tag without its package skipped with a warning, two
    tags for one version on different commits giving the error only when
    that version is tried, both forms on one commit giving the
    `<name>-v<version>` tag, a release with a path dependency skipped with
    its warning, a skipped tag warned about once when it is tried again,
    and that the tags of a repository are listed once per command.
  - [x] 14I6: **Choosing with `pubgrub`** (10D5, 3D8, 14D1, 14D2; after
    14I5, 12I2). Everything else of 14I1 except the text of the conflict
    reports: the packages, sets of versions and `choose_version` of the
    conventions, the locked versions, the dependencies of each version
    that is tried, the rules for sources with the warnings for unchecked
    requirements and the error for two sources, branch and `rev`
    dependencies, and the error for the index. *Done when:* the tests of
    14I1 that do not look at the text of a conflict report pass, and the
    property tests.
  - [x] 14I7: **Conflict reports** (10D5, 14D1, 14D2; after 14I6). KnapSaC's
    own walk of the `DerivationTree`, with the reports of the design's
    examples. *Done when:* the tests of 14I1 for the conflict reports pass,
    including a skipped version left out of a printed range.
- [x] 14I2: **Module clashes between packages** (10D2, 10D5, 10D18, 10D21, 14D2; after 14I1,
  13I3). On every build, after choosing the versions or finding that the lock
  file fits, fail if two packages in one build contain
  a module with the same name, compared without case, with the chains of dependencies and the
  suggestions of the design, and fail if a dependency has no library, with its
  chain. *Done when:* tests show the design's example of a module in two
  packages, including the chains, modules `Fft` and `FFT` in two packages,
  with an error that names both, and a dependency on a package with only an
  executable, and a module added to a path dependency while the lock file
  fits.
- [x] 14I4: **Modules that `sac2c` finds** (10D2, 10D5, 10D21, 14D2; after 14I2). Find the
  modules that `sac2c` finds through `sac2crc`, and the compiler's own modules,
  as the design describes, and fail if a package or the project has a module
  with one of their names, compared without case. List the directories through
  the read-only functions of 3I7. Ask `sac2c -C` also for `VARIANT` and `TREE_DLLEXT`,
  and list trees with and without the variant. Run every call of `sac2c` in a
  new empty directory, with absolute paths, check the target's name, and refuse
  values of `sac2c -C` that the design forbids; 15I4 uses the same code.
  *Done when:* tests show the
  error with the file that `sac2c` would load, with a stand-in for `sac2c` that
  prints given settings, also for a tree with the variant, a tree without it,
  and an extension other than `.so`, a module `array` against a tree of
  `Array`, and a module `SacPrelude`; that a missing tree directory and empty
  and relative entries in the paths are skipped; that a `-C` value with `/`,
  `..` or, except for `VARIANT`, an empty one, and a target name such as `../x`
  are refused; that the call runs in an
  empty directory that is removed afterwards;
  and a test that uses the real `sac2c` finds its own modules, or is skipped
  with a clear message if it is not installed.
- [x] 14I3: **The lock file in practice** (10D5, 10D12, 10D21, 14D2; after 14I1, 12I4). Check whether the
  lock file still fits, as described in *When the lock file changes*, with the
  `dir` of each package found again from its manifest entry, and its
  `dependencies` compared with its `KnapSaC.toml`, and choose
  again only then, keeping every locked package that still fits. Add `--locked`
  to the library, which 15I2 adds to the commands, and `knapsac update` with its forms and `--dry-run`, and print each change.
  Keep every other locked version with `knapsac update <name>`, and refuse a
  name that is not in the build. Accept a moved or missing tag only through
  `knapsac update`, with no names or with the package's name. Take the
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
  and is accepted by `knapsac update <name>`, that a locked tag that is gone
  while its commit is in the cache gives the error when choosing again, that
  `knapsac update <name>` gives the error with the packages that would also
  have to change and the command that changes them, that naming the project
  or a path dependency changes nothing, that a `dependencies` list changed by hand makes the lock
  file not fit, and that checking the lock file
  with every locked version in the cache does not contact the remote, that
  `knapsac update` waits for another process that holds `target/build.lock`
  and prints that it waits, and that it creates `target/` with only
  `build.lock` in a project without one. These
  tests use the library, except those of `knapsac update`.
  The step is split into two parts, because it is too large for one session:
  - [x] 14I8: **Whether the lock file fits** (10D5, 10D12, 10D21, 14D2; after
    14I1). In the library: take the project lock, check whether the lock file
    still fits, as described in *When the lock file changes*, with the `dir` of
    each package found again from its manifest entry, and its `dependencies`
    compared with its `KnapSaC.toml`, and choose again only then, keeping every
    locked package that still fits, print each change and write the lock file,
    or fail with `--locked`. *Done when:* library tests show that a new
    version of a dependency does not change the lock file by itself, that a
    changed requirement changes only the packages that no longer fit, that an
    unused package is removed, that a `dir` changed by hand to another package
    of the repository, or to one the root `KnapSaC.toml` does not list, makes
    the lock file not fit, so that it is written again with the right `dir` and
    `--locked` fails, that `--locked` fails instead of writing, that `--locked`
    without a lock file is an error, that a `dependencies` list changed by hand
    makes the lock file not fit, that checking the lock file with every locked
    version in the cache does not contact the remote, and that the project
    lock creates `target/` with only `build.lock` in a project without one.
  - [x] 14I9: **`knapsac update`** (10D5, 10D12, 10D21, 14D2; after 14I8,
    12I4). The command with its forms and `--dry-run`, holding the project
    lock, which prints each change; with names, every other locked package
    offered only its locked version, the conflict error with the command that
    also changes the locked packages in it, and a name that is not in the build
    refused. The errors of a moved or missing locked tag when choosing again,
    accepted only by `knapsac update` with no names or with the package's
    name. *Done when:* the remaining tests of 14I3 pass: `knapsac update` and
    `knapsac update <name>` move to newer versions and print the changes,
    `--dry-run` writes nothing, a branch only moves with `knapsac update`, a
    moved tag gives the design's error and is accepted by
    `knapsac update <name>`, a locked tag that is gone while its commit is in
    the cache gives the error when choosing again, `knapsac update <name>`
    gives the error with the packages that would also have to change and the
    command that changes them, naming the project or a path dependency changes
    nothing, and `knapsac update` waits for another process that holds
    `target/build.lock` and prints that it waits, and creates `target/` with
    only `build.lock` in a project without one.

- [x] **Full review** (*Procedures* in doc/dev/claude.md).

- [x] 14D3: **Findings of the full review** (10D5, 14D2). Settle in the design
  and the [conventions](../conventions.md) what the full review found:
  the warnings for unchecked requirements are printed on every command that
  uses the lock file, also when it fits (R2);
  the error for a project whose `KnapSaC.toml` has only `[packages]`, and that
  `knapsac update` may leave `target/build.lock` there, because it takes the
  project lock first (R7);
  path dependencies are compared as text after removing `.` and `..`, without
  resolving symbolic links (R8);
  the texts the steps chose: the `--locked` error for a lock file that no longer
  fits, a dependency without a library, the update line of an accepted moved
  tag and of a changed tag on the same commit (R4), the two texts for a module
  that `sac2c` finds in the project or among its own modules, and the
  `[packages]`-only error (R9);
  and the order within the areas in *The modules*: `sac2c` and the cache
  before `resolution`, building after them (R10). *Done when:* the pages
  describe these, and 14I10 and 14I11 match them.
- [x] 14I10: **Fixes from the full review** (10D5, 14D2; after 14I9). A `version`
  requirement is checked when `KnapSaC.toml` is read, with its line and field,
  and kept as a `VersionReq`, so a release with an invalid one is skipped with
  its warning and `ResolutionError::Requirement` goes away (R1). The report of
  `knapsac update <name>` keeps the line of a requirement on a kept package
  whose locked version it excludes (R3). `Sac2c::setting` refuses a value with
  a line break or another control character; confirm the format of
  `sac2c -C` in `sac2c`'s source, which the user allows reading in
  `/home/niek/sac/sac2c` (`RSCprintConfigEntry` in
  `src/libsac2c/global/resource.c`), and wait if the read is refused (R5).
  *Done when:* tests show a skipped release with an invalid requirement and the
  project's error with its line, the report of R3 with `matrix depends on fft
  ^2`, and a stand-in `sac2c` that prints two lines refused; and the format of
  `sac2c -C` is confirmed or the step waits for it.
- [ ] 14I11: **Messages and paths from the full review** (14D3; after 14I10).
  The warnings for unchecked requirements also when the lock file fits,
  collected by the fit check (R2). A change of only the tag on the same commit
  printed as `Updating fft v1.0.0 (tag v1.0.0 -> fft-v1.0.0)` (R4). A path
  dependency read from its normalized directory, as `choice::Provider` already
  compares it, instead of from the path as written (R8). The `[packages]`-only
  error with its line that lists the packages, and the `--locked` error for a
  lock file that no longer fits with ``commit the changed KnapSaC.lock`` (R9).
  The order within the areas in the documentation of `src/lib.rs` (R10), and
  every text of 14D3 as the design gives it. *Done when:* tests show the
  warning with a fitting lock file, the line of a changed tag, a path
  `a/link/../b` read from `a/b`, and the `[packages]`-only error with and
  without packages, and the messages match the design.

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
