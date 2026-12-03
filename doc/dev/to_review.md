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

## Review findings

Findings from the current design check or full review.
