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

## Review findings

Findings from the current design check or full review.
