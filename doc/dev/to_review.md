# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

### 14I1, split; part 14I5: versions from tags

14I1 was too large for one session, so it is split into 14I5 (versions from
tags, done here), 14I6 (choosing with `pubgrub`) and 14I7 (the conflict
reports), as parts in the phase file. Check that the split and the *Done when*
of each part cover all of 14I1's.

What it did:

- New area module `knapsac::resolution` (`src/resolution/`), with
  `ResolutionError` (in `knapsac::Error`) and `resolution::tags`:
  `tag_version` reads a tag of either form; `Releases` lists the tags of each
  repository once per command (`versions`), and `try_version` finds a version
  through `Cache::git_package`, skips it with the design's warnings, warns
  about each tag once (by normalized URL and tag), keeps each result for the
  command (`is_skipped` tells 14I6/14I7 which versions were skipped), and
  gives `ResolutionError::TwoTags` with the design's lines.
- `CacheError::UnversionedDependency` got a field `dir` (boxed, for Clippy's
  size limit), so that a `v<version>` tag of a package in a directory with a
  path dependency is skipped without a warning, like any other `v<version>`
  tag that is not the root package.
- `TestDir::new_commit` adds a commit to a bare remote, for tests with several
  versions.

Small decisions:

- The names `resolution`, `tags`, `Releases`, `VersionTags`, `TagForm`,
  `tag_version`, `try_version`, `is_skipped`.
- The warning's reason for a release with a dependency on a branch or a
  commit: `its KnapSaC.toml has a dependency on a branch of plot` and `… on a
  commit of blas` (the design only says "a dependency on a branch").
- A `v<version>` tag whose root `KnapSaC.toml` is missing or not valid is
  warned about, also when the version is tried for another package of the
  repository; each tag only once.
- With both tags on different commits and only one of them a valid version
  (such as `v1.2.3` of another root package), that one is the version, without
  an error.
- A version that is not among the known versions counts as skipped.

What to check: the tests in `src/resolution/tags_test.rs`, one per case of
14I5's *Done when*, and the property test of `tag_version`. No tests were
changed or removed.

### 14I6: choosing with `pubgrub`

What it did:

- Added the dependency `pubgrub` 0.4.0 (named in the conventions), with
  `version-ranges`, `priority-queue`, `rustc-hash`, `smallvec` and `log`.
- New module `knapsac::resolution::choice`: `choose_versions(project_dir,
  project, locked, git, cache, output) -> LockFile`. A `pubgrub` package is a
  `PackageId` (name and `PackageSource`: project, path, or Git by normalized
  URL with versions, a branch or a commit). Packages without versions have
  `0.0.0`, and every requirement on them is the full set. A requirement is the
  union of the known versions that `VersionReq::matches` accepts.
  `choose_version` tries the locked version first, then from the highest down,
  through `Releases::try_version`. The dependencies of a version come from its
  manifest entry; a branch or `rev` package is read at its commit (a locked
  branch keeps its locked commit). The project's declarations replace the
  others, a dependency on the project's name is the project, and the
  unchecked requirements are warned about after the choice, only for versions
  in the result. Two sources for one name in the result give
  `ResolutionError::TwoSources` with the design's lines and shortest chains.
- New `ResolutionError` variants: `Conflict` (holding `pubgrub`'s
  `DerivationTree`, with a temporary message until 14I7), `TwoSources`,
  `IndexNotSupported`, `Requirement`, `NotInCommit`, `Dependency` (boxed, for
  Clippy's size limit on `knapsac::Error`).

Small decisions:

- The names `choice`, `choose_versions`, `PackageId`, `PackageSource`,
  `GitSource`, `VersionSet`, and the private trait `Repositories`, which lets
  the property test use packages in memory instead of Git repositories.
- The result is a `LockFile`, which 14I3 compares and writes.
- Priority in `pubgrub`: packages with fewer versions in their set first.
- Path dependencies are compared by their directory with `.` and `..` removed
  as text. The lock file gets the path relative to the project's directory,
  or the absolute path if the first declaration used `absolute-path`.
- Wording of errors the design does not give:
  `matrix depends on fft from the package index, which KnapSaC does not
  support yet`; ``<package> requires fft `one`, which is not a valid version
  requirement``; `<url> at <commit> does not give the package plot: <reason>`
  for a branch or `rev` whose commit does not contain the package; a `rev`
  source in the two-sources error is `from <url>, commit <commit>`.
- A requirement that no known version fits is, for now, a plain `Conflict`.
  14I7 recognizes it in the tree and writes its report.

Left for later steps: the conflict reports and the table of requirement texts
(14I7); offering only the locked version with `knapsac update <name>`, and
the errors for a moved or missing locked tag when choosing again (14I3).

What to check: the tests in `src/resolution/choice_test.rs`, one per case of
14I6's part of 14I1's *Done when* (backtracking, pre-releases, a skipped
release, a skipped tag warned about once when the choice goes back, the
project's source, two sources from two Git URLs and from two branches, branch
and `rev`, a branch with a path dependency, unchecked requirements only for
the result, a dependency back on the project, the index), and the property
test, which also checks by trying every choice that a conflict has no
solution. No tests were changed or removed.

### 14I7: conflict reports (and 14I1 ticked)

What it did:

- `choose_versions` turns `pubgrub`'s `DerivationTree` into the design's
  reports with its own walk, after `collapse_no_versions`.
  `ResolutionError::Conflict` now has `name` and `details` (and keeps the
  tree, for 14I3's `knapsac update <name>`), with the message
  `no version of <name> fits all requirements`. New variant
  `ResolutionError::NoKnownVersion { name, requirement, details }`:
  `no version of fft fits ^0.5`, with a chain line per depending package, the
  count and range of the versions (`has 12 versions, 0.1.0 to 0.3.4`,
  `has 1 version, 0.1.0`, `has no versions`), and the line for fitting
  versions that were all skipped.
- `convert` fills a table of requirement texts (`VersionReq`'s own form, so
  `"0.3"` prints as `^0.3`). Versions of a depending package are printed from
  the known versions that were not skipped; the trait `Repositories` got
  `is_skipped` for this (`Releases::is_skipped` from 14I5).
- 14I1 is ticked: all three parts are done, and its *Done when* is covered by
  the tests of 14I5, 14I6 and 14I7. The `knapsac update <name>` form of the
  report (without the line for the locked package, with "To change these
  too") is 14I3's.

Small decisions:

- The names `NoKnownVersion`, `Requirement`, `conflict`, `conflicting`,
  `eliminated`, `shortest_chains`, `and_list`.
- The package of the conflict: the package whose requirements in the tree
  together leave no known version that was not skipped; otherwise the one
  that the deepest derivation in the tree removes. (`pubgrub` does not always
  derive in the order of the report, so the tree's order alone gave `blas`
  instead of `fft` in the design's example.)
- Order of the lines: the project's requirements first, and among them the
  one on the package of the conflict, then by the length of the chain to the
  depending package, then by name. Requirements of several versions of one
  package with the same set are merged into one line (`depend`, plural).
- The "So" line names the project's requirements in the tree, the one on the
  package of the conflict last: `So matrix cannot use blas ^1.2 together with
  fft ^0.3.` Without a requirement of the project on that package, the last
  of the others is last (`So matrix cannot use a ^1 together with b ^1.`), and
  with only one, `So matrix cannot use a ^1.`
- Versions with gaps among the known versions are printed as runs:
  `1.2.0 to 1.3.0 and 1.4.1`. One skipped version that fits:
  `0.5.0 fits, but was skipped (see the warnings above)`.
- The count and range of `has N versions` leave out skipped versions, as the
  design's example does (0.5.x are not in `0.1.0 to 0.3.4`).

What to check: the new tests in `src/resolution/choice_test.rs`
(`no_version_fits_gives_the_report_of_the_design`, with a skipped version
left out of the range, `a_conflict_below_the_project_names_the_package_of_the_conflict`,
`no_known_version_fits_gives_the_versions_that_exist`,
`no_known_version_fits_when_every_fitting_version_is_skipped`,
`a_repository_without_versions_has_no_versions`). Changed: the test
`no_fitting_choice_is_a_conflict` was removed, because the new tests check the
same cases with their reports; the property test accepts `NoKnownVersion` as
well as `Conflict` for a universe without a solution, and checks that a
conflict ends with the "So" line.

### 14I2: module clashes between packages

What it did:

- New module `knapsac::resolution::modules`: `check_modules(project_dir,
  project, lock, git, cache, output) -> BTreeMap<PackageName, BuildPackage>`,
  for 15I2 to call on every build after choosing or after 14I3 finds that the
  lock file fits. A `BuildPackage` is the package's directory (project, path
  dependency, or its directory in the source entry), its `Package` and its
  modules from `find_modules`, so that 14I4 and 15I5 can use them.
- It first reads the `KnapSaC.toml` of every package in the lock file (Git
  packages through their manifest entry, at the locked tag or commit), nearest
  to the project first, and fails for a dependency without a library before
  anything is downloaded. Then it downloads each Git package's source with
  `Cache::git_source`, which records `.used`, finds the modules, and compares
  them by `ModuleName::folded`.
- New `ResolutionError` variants: `ModuleClash { module, also, packages,
  details }`, `NoLibrary { package, details }` and `Library(Box<LibraryError>)`.
- `choice::shortest_chains` is now generic, so that it also works on the lock
  file's names.

Small decisions:

- The names `modules`, `check_modules`, `BuildPackage`, `ModuleClash`,
  `NoLibrary`, `clash_heading`, `or_list`.
- The text of the error for a dependency without a library, which the design
  does not give:

  ```text
  error: tool 1.0.0 has no library, so it cannot be a dependency
    matrix → solvers depends on tool
  ```

  It could be added to `configuration-file.md` as an example.
- In the clash report: packages are ordered by the length of their chain,
  then by name (the design's example has `fft` before `fastfourier`); the
  first package's form of the name is the main one, the others are in
  `(also …)`; the columns are padded to the longest left part plus 4 spaces,
  as in the example; the "top of a chain" is each chain's second name, and the
  project itself (chain `(matrix)`) has none; the line about `=` is left out
  when no package in the clash has a version (only the project and path,
  branch or `rev` dependencies); with more than two packages the heading says
  `is in 3 packages` and lists them all. Only the clash with the lowest name
  (without case) is reported.
- A locked Git package whose version no longer contains it is
  `ResolutionError::NotInCommit`; 14I3's check of `dir` normally finds this
  first.

What to check: the tests in `src/resolution/modules_test.rs`: the design's
example with its chains, `Fft` and `FFT`, a dependency on a package with only
an executable (and that nothing was downloaded), a module added to a path
dependency while the same lock file is used, and the download with `.used`.
No tests were changed or removed.

### 14I4: modules that `sac2c` finds

What it did:

- `knapsac::sac2c` has `Target` (the name's check of the design, for 15I4 to
  use for `-t` and the settings file), and `Sac2c::new(path,
  sac_tree_path)`, with:
    - `run(args, work_dir)`: runs `sac2c` in `work_dir`, which it removes
      first if a leftover exists, creates, and removes after the call, also
      when the call fails. The path of `sac2c` and `work_dir` must be
      absolute (a panic otherwise, as a bug). It returns the raw
      `process::Output`, so that 15I5 can tell an exit code from a signal.
      15I4 uses it for `-V`, `-prsc` and `-M`.
    - `setting(target, name, work_dir)`: `sac2c -t <target> -C <name>`,
      without the line break at the end.
    - `found_modules(target, work_dir) -> FoundModules`: the six settings,
      the refused values, and the trees in `TREE_OUTPUTDIR`, `SAC_TREE_PATH`
      and `TREEPATH` in `sac2c`'s search order, through `list_dir`. Each
      `FoundTree` has its module, path, whether it has the variant, size and
      time of change (for 15I4's build identity). `FoundModules::find(module)`
      gives the tree that `sac2c` would load, or one of the compiler's own
      modules.
- `knapsac::resolution::modules::check_found_modules(project, lock,
  packages, found)`, which 15I2 calls after `check_modules`, with the new
  `ResolutionError::FoundBySac2c { module, package, details }`.
- New `Sac2cError` variants: `InvalidTarget`, `Start`, `Failed` (its output
  in the details), `NotUtf8`, `Setting` and `FileAccess`.
- `TestDir::sac2c(settings)`: a stand-in for `sac2c` that prints the given
  settings and logs its working directory, the names in it and
  `SAC_TREE_PATH` to `sac2c.log`.

Small decisions:

- The names above, and `OWN_MODULES`, `path_part`, `describe`.
- `Sac2c` takes `SAC_TREE_PATH` from its caller (the library reads no
  environment variables) and passes that same value to `sac2c`, or removes
  the variable, so that the trees that KnapSaC lists and the ones that
  `sac2c` searches always agree.
- A relative or empty `TREE_OUTPUTDIR` is left out like a relative entry of
  `TREEPATH`. A path given more than once is listed once. Besides a missing
  directory, a path whose part is a file (`NotADirectory`) is skipped too;
  other errors of listing, such as missing permissions, are errors.
- A file name is read as a tree with the variant first, then without it; a
  name whose module part is not a valid module name is ignored.
- `find` prefers a tree with the variant, then the search order, and a tree
  with the module's exact case before one that differs only in case.
- Texts the design does not give: for one of the compiler's own modules
  without a tree, the second line is `sac2c loads its own module sacprelude
  for every program`; for a module of the project itself, the last line is
  `Rename the module.` instead of asking a maintainer. The target's error is
  ``error: `../x` is not a valid target: a target's name consists of ASCII
  letters, digits and `_`, and is at most 64 characters long``. A failed `-C`
  is ``error: `sac2c -t seq -C SBI` failed (exit status: 1)`` with its output
  below. The value in the error for a refused setting is quoted with Rust's
  `{:?}`, so that `"../seq"` looks as in the design.
- Only the first module found (nearest package, then lowest name) is
  reported.
- The real `sac2c` test takes `sac2c` from `KNAPSAC_SAC2C` or `PATH`, and
  `SAC_TREE_PATH` from the environment, and checks that the tree of
  `sacprelude` or `sacprelude_d` is found. `sac2c` is not installed here, so
  it printed its "skipped" message.

What to check: the tests in `src/sac2c_test.rs` (search order, variant, an
extension `.dylib`, case, own modules, skipped directories and entries,
including a relative entry that would find a tree if it were followed,
refused settings and targets, the empty directory with its leftover removed,
a failed call, a missing `sac2c`, the real `sac2c`) and the three new tests in
`src/resolution/modules_test.rs`. No tests were changed or removed.

Not done: confirming in `sac2c`'s source (`RSCprintConfigEntry` in
`global/resource.c`) that `-C` prints the value followed by one line break.
Both reads were refused: the Read tool on
`/home/niek/sac/sac2c/src/libsac2c/global/resource.c` (outside the working
directories) and `grep -n -A 25 "^RSCprintConfigEntry"
/home/niek/sac/KnapSaC/vendor/sac2c/src/libsac2c/global/resource.c` (auto
mode). `setting` assumes the line break, and removes one `\n` or `\r\n`.

### 14I3, split; part 14I8: whether the lock file fits

14I3 was too large for one session, so it is split into 14I8 (the library:
whether the lock file fits, choosing again, `--locked` and the project lock,
done here) and 14I9 (`knapsac update`, with names, `--dry-run`, and the
errors of a moved or missing locked tag when choosing again), as parts in the
phase file. Check that the two parts' *Done when* cover all of 14I3's.

What it did:

- `knapsac::project::ProjectLock::take(project_dir, output)`: creates
  `target/` if needed and takes `target/build.lock` exclusively, printing
  `Waiting for another KnapSaC process that uses this project` once while it
  waits. New `ProjectError::Lock`.
- New module `knapsac::resolution::locking` with
  `lock_versions(project_lock, project, locked, git, cache, output) ->
  LockFile`, for 15I2 (and 14I9) to call. It takes the `ProjectLock` as proof
  that the lock is held, reads `KnapSaC.lock` and walks the build from the
  project: each declaration (with the project's sources, and the project's
  name as the project) must match the locked package's source, branch or
  `rev`, and requirement; a path dependency is read from disk, and a Git
  package from its manifest entry at the locked tag or commit, whose `dir`
  must be the locked one; each package's `dependencies` must be its declared
  names; and every locked package must be reached. If it fits, the lock file
  is returned unchanged. Otherwise `choose_versions` runs with the old lock
  file (which keeps the locked versions that still fit), each change is
  printed, and the file is written (only if it differs).
- New `ResolutionError` variants: `NoLockFile` (the design's text),
  `LockedDoesNotFit { details }` and `LockFile(Box<LockFileError>)`.
- `choice::normalize`, `choice::requirement_text` and `modules::describe` are
  now `pub(super)`, for the new module.

Small decisions:

- The names `locking`, `lock_versions`, `ProjectLock`, `take`,
  `project_dir`, `NoLockFile`, `LockedDoesNotFit`.
- The text of `--locked` for a lock file that does not fit, which the design
  does not give:

  ```text
  error: KnapSaC.lock no longer fits, and --locked does not allow changing it
    matrix requires fft ^2, but KnapSaC.lock has fft 1.0.0
    Run `knapsac build` without --locked, and add KnapSaC.lock to Git.
  ```

  Only the first thing that does not fit is named. The other reasons:
  `matrix depends on window, which KnapSaC.lock does not have`;
  `matrix depends on fft from another source than the one in KnapSaC.lock`;
  `KnapSaC.lock has blas in libs/lapack, but <url> at blas-v1.0.0 (3147391d)
  has it in libs/blas`; `<url> at <revision> does not give the package blas:
  <reason>`; `the dependencies of fft 1.0.0 in KnapSaC.lock are not those
  that its KnapSaC.toml declares`; `oldfft 0.2.9 in KnapSaC.lock is no longer
  needed`; `KnapSaC.lock is not that of the project matrix`. Both errors say
  `knapsac build`, as the design's text does, also for `knapsac run`.
- A locked version whose `KnapSaC.toml` has a path, branch or `rev`
  dependency, and a lock file whose requirement no longer parses, are
  handled as by choosing: the first does not fit, the second is the error
  for an invalid requirement. A dependency from the index is the error that
  the index is not supported yet.
- Changes are printed only for packages from the index or Git (the project
  and path dependencies have no version): `Adding fft v1.0.0`,
  `Removing blas v1.0.0`, `Updating fft v1.0.0 -> v1.1.0`,
  `Updating plot main 5d2b8f1e -> 0a9c7e5b`, a rev as its short commit, and
  only the URLs when only the URL changed. A change of only `dir` or
  `dependencies` prints nothing. Without a lock file, every package is
  `Adding`.
- In the library tests, the `Waiting` line is left out of the compared
  messages: a test that starts `git` at that moment holds a copy of the lock
  in the new process until it runs `git`, so a lock can wait briefly.
- Until 14I9, choosing again does not notice a locked tag that moved or is
  gone (a comment in `lock_versions` says so).

What to check: the tests in `src/resolution/locking_test.rs`, one per case
of 14I8's *Done when*, and the two new tests in
`src/project/project_test.rs` (only `build.lock` in a new `target/`, and the
waiting message). No tests were changed or removed.

### 14I9: `knapsac update` (and 14I3 ticked)

The last part of 14I3, so 14I3 is ticked too.

What it did:

- `choice::choose_versions` (and `choose_with`) take a `Keep` instead of
  `Option<&LockFile>`: `Keep::Nothing` (no lock file, or `knapsac update`),
  `Keep::Fitting(lock)` (a build: every locked package preferred while it
  fits) and `Keep::AllBut(lock, names)` (`knapsac update <name>...`: the
  named packages chosen again, every other locked package offered only its
  locked version, as the conventions say, and a branch keeping its commit).
- A kept locked version is known even when its tag is gone, and before it is
  tried, `choose_version` checks its locked tag against the listed tags
  (new `Repositories::check_locked_tag`, which reuses the cache's
  `check_tag`, now `pub(crate)`). So choosing again gives the existing
  `CacheError::MovedTag` or `MissingTag`, also when the locked commit is in
  the cache; only packages chosen again (all with `knapsac update`, or the
  named ones) accept the new commit or choose another version. The comment
  in `lock_versions` about 14I9 is gone.
- With `Keep::AllBut`, a conflict report leaves out the lines of the
  requirements on kept packages, names a kept package with its locked
  version in the conclusion, leaves kept packages out of the "no known
  version" check, and ends with
  ``To change these too, run `knapsac update <names>`.``, with the given
  names and the kept packages in the report, sorted. This gives the design's example exactly.
- `locking::update_versions(project_lock, project, names, dry_run, …)`:
  refuses a name that is not in the lock file (or, without one, in the
  result) with the new `ResolutionError::NotInBuild` (the design's text)
  before anything is written, chooses with `Keep::Nothing` or
  `Keep::AllBut`, prints the changes as `lock_versions` does, and writes the
  file unless `dry_run`.
- `project::read_project(project_dir)` reads the project's `[package]`, with
  the new `ProjectError::NoPackage` and `ProjectError::Configuration`.
- `commands::update::update(project_dir, names, dry_run, cache_root,
  output)` takes the project lock (also with `--dry-run`), reads the
  project, opens the cache and calls `update_versions`. The program has the
  command `knapsac update [NAME]... [--dry-run]`; `Context::project` is no
  longer marked as unused.

Small decisions:

- The names `Keep` (`Nothing`, `Fitting`, `AllBut`), `check_locked_tag`,
  `update_versions`, `NotInBuild`, `read_project`, `NoPackage`,
  `commands::update`.
- A moved tag accepted by `knapsac update` prints
  `Updating fft v1.0.0 5d2b8f1e -> 0a9c7e5b`, like a branch; before, it
  would have printed the URL twice. The design does not give this form.
- A project whose `KnapSaC.toml` has only `[packages]` is the error
  `` `<path>` has no [package], so it describes no package to build ``. The
  design only says that such a file cannot be built.
- The project lock is taken before `KnapSaC.toml` is read, so an invalid
  `KnapSaC.toml` still creates `target/build.lock`.
- A kept package whose locked version no longer fits its requirement gets an
  empty set with `knapsac update <name>`, which becomes a conflict with the
  suggestion, rather than the error for a requirement that no known version
  fits.

What to check: the new tests in `src/resolution/locking_test.rs` (a moved
tag noticed when choosing again and accepted only by updating its package; a
gone tag with its commit in the cache; update with names keeping the other
versions; the conflict with the command; a name not in the build, with and
without a lock file; naming the project or a path dependency; a branch that
only moves with `knapsac update`), the program's tests in `tests/update.rs`
(moving to newer versions with the printed changes, `--dry-run`, the error
for a name, the conflict on standard error, `target/` with only
`build.lock`, and waiting for another process), and the `NoPackage` test in
`src/project/project_test.rs`. Changed tests: the callers of
`choose_versions` and `choose_with` in `choice_test.rs` and
`modules_test.rs` pass a `Keep` instead of an `Option`; the `Universe` of
the property tests implements `check_locked_tag` as unreachable. No tests
were removed.

### 14I10: fixes from the full review

What it did:

- R1: `Dependency::Index::version` and `GitReference::Version` hold a
  `semver::VersionReq`, checked when `KnapSaC.toml` is read. An invalid one
  is `ConfigurationError::Invalid` with its line and field (such as
  `dependencies.fft.version`) and the new `Problem::Requirement`:
  `` `one` is not a valid version requirement: <semver's reason> ``. So a
  release with one is skipped with the existing warning for an invalid
  `KnapSaC.toml`, and `ResolutionError::Requirement` is gone.
  `choice::requirement_text` is now `requirement_of` and returns the
  `VersionReq`. Messages are unchanged, because they already printed the
  parsed requirement.
- R3: with `knapsac update <name>`, a requirement on a kept package that
  excludes its locked version keeps its line in the conflict report, with
  the requirement (`matrix depends on fft ^2`), and the conclusion uses it
  too (`So matrix cannot use fft ^2.`, before: `fft 1.0.0` and no line).
- R5: `sac2c`'s source confirms the format: `RSCprintConfigEntry` prints a
  string setting with `printf ("%s\n", ...)`, without quoting. `Sac2c::setting`
  removes that one `\n` and refuses a value with any control character
  (`char::is_control`, so also `\r` and a tab) with the new
  `Sac2cError::ControlCharacter`.

Small decisions:

- The texts, which the design does not give:
  `` `one` is not a valid version requirement: unexpected character 'o' while parsing major version number ``
  (the reason of the field's error), and
  `sac2c -t seq -C SBI gives "seq\nmt_pth", which contains a line break or another control character`.
- `Sac2c::setting` no longer removes a `\r` before the final `\n`, since
  `sac2c` never prints one; such a value is now refused.

What to check: the new tests
`a_requirement_that_is_not_valid_is_an_error_with_its_line`
(`configuration_test.rs`),
`a_release_with_a_requirement_that_is_not_valid_is_skipped_with_its_warning`
(`choice_test.rs`, which replaces the removed
`a_requirement_that_is_not_valid_is_an_error`),
`update_with_names_reports_the_requirement_that_excludes_a_kept_version`
(`locking_test.rs`) and
`a_setting_with_a_line_break_or_another_control_character_is_refused`
(`sac2c_test.rs`). Changed tests: the expected dependencies in
`configuration_test.rs` are `VersionReq`s instead of strings.

### 14I11: messages and paths from the full review

What it did:

- R2: `lock_versions`' fit check collects the warnings for unchecked
  requirements while it walks the declarations (a requirement on the
  project, a path dependency, or a branch or `rev`), with the texts of
  `choose_versions`, built from the lock file's entries, each once. They are
  printed only when the lock file fits; otherwise `choose_versions` prints
  its own.
- R4: `print_changes` prints a version that keeps its commit but gets
  another tag as `Updating fft v1.0.0 (tag v1.0.0 -> fft-v1.0.0)`. Before,
  it printed the URL twice.
- R8: `normalize` moved from `resolution::choice` to
  `project::dependency` (public, with a doc test), and `path_package` reads
  the package from the normalized directory, which is also its `dir`, so
  building uses it too, and the errors of a path dependency name it.
- R9: `ProjectError::NoPackage` has `details`, the line that lists the
  packages in `[packages]`, or none. The `--locked` error for a lock file
  that no longer fits ends with ``commit the changed KnapSaC.lock``; the one
  without a lock file keeps ``add KnapSaC.lock to Git``, as the design says.
- R10: the documentation of `src/lib.rs` gives the order within the areas.
- The other texts of 14D3 (a dependency without a library, the moved tag,
  the two texts of a module that `sac2c` finds) already matched the design.

Small decisions:

- The packages in the `[packages]`-only error are sorted by name (the
  design's example has `fft2d and blas`, in the file's order, which the
  parsed `BTreeMap` does not keep). With one package:
  `It lists the package blas. Run KnapSaC in its directory.`; with three,
  `blas, fft2d and lapack`.
- The order of several unchecked warnings with a fitting lock file is the
  order of the walk (breadth first from the project, names sorted), which
  may differ from the order when choosing.

What to check: the new tests
`unchecked_requirements_are_warned_about_also_when_the_lock_file_fits` and
`another_tag_on_the_same_commit_is_printed_with_both_tags`
(`locking_test.rs`), `a_path_is_read_from_its_directory_without_dot_dot_as_text`
(with a symbolic link) and `normalize_removes_dot_and_dot_dot_as_text`
(`dependency_test.rs`). Changed tests:
`a_project_with_only_packages_describes_no_package` (`project_test.rs`) now
checks the line with three, two, one and no packages; the expected
directories in `dependency_test.rs` and
`a_module_added_to_a_path_dependency_while_the_lock_file_fits_is_found`
(`modules_test.rs`) are normalized (`utils` instead of `matrix/../utils`);
the expected `--locked` text in `locking_test.rs`. No tests were removed.

## Review findings

Findings from the current design check or full review.

