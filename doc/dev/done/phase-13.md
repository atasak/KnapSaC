# Phase 13: the central cache

This phase downloads versions of packages into the
[central cache](../../design/central-cache.md). It has no *Design steps* item or design
check, because [phase 10](../done/phase-10.md) designs it; 13D1 settles a gap
found while implementing, and 13D2 one found in the full review. Tests only use temporary local
repositories, also as remotes, and a cache in a temporary directory.

- [x] 13I9: **Module layout** (stands alone). Group the library's modules into
  directories, one for each layer, so that the cache and the later phases each
  get their own directory: `file_access/` (`mod.rs`; `git.rs` with
  `git_command`, `run_git`, `check_remote`, `repository_root` and the
  environment they remove, moved out of `file_access.rs`; `guard.rs`, which
  was `real_directories_guard.rs`), `manifest/` (`identifiers`, `git_url`,
  `configuration`, `lock_file`, and `toml_reading` as `pub(super)`),
  `project/` (`find_project` in `mod.rs`, and `library`), `commands/`
  (`init`), and `testing/` (`mod.rs`, and `proptest_config`). `output` and
  `sac2c` stay where they are. Each test file moves with its module. Add no
  re-exports, so that each item has one path, and update every path that names
  a moved item: in `main.rs`, the doc tests, `tests/` and the documents. Add
  the layout to the [conventions](../conventions.md), with the rule that a
  layer only uses the layers before it: `output`, `file_access`, `manifest`,
  `project`, the areas such as the cache, `commands`, and then the program.
  Add *manifest* to the [glossary](../../glossary.md). *Done when:* no module
  is left directly in `src/` apart from `lib.rs`, `main.rs`, `output.rs` and
  `sac2c.rs`, no module uses a later layer, and all checks pass with the same
  tests as before, none changed apart from their paths.
- [x] 13I1: **Layout and locking** (10D4, 10D10, 3D11; after 3I7, 13I9). Create the cache at
  a path given by the caller, with its `version` file, and refuse a path with
  the characters that the design forbids. Make entries as described in
  *Making an entry*: the shared lock on `cache.lock`, a lock per entry, writing
  into `tmp/` and renaming, and removing a leftover from an interrupted run. A
  process that cannot get a lock waits and says once what it waits for. Create
  the files that record use with each entry, and set them as the design
  describes. Compute `<repo-key>` and
  `<package-key>`. Also the default location and `KNAPSAC_HOME`, which only the
  program reads. *Done when:* tests show that two processes making the same
  entry at once make it once and both use it, that leftovers `tmp/<entry>`,
  `tmp/<entry>.git` and `tmp/<entry>.cwd` are removed before the entry is made,
  that a failed write leaves no entry and none of these three, that a cache with another
  `version` and a path with a space are refused, and that two spellings of one
  URL give the same key, also for an scp-like URL, whose key differs from
  that of the `ssh://` URL.
- [x] 13I2: **Listing versions** (10D4, 10D10, 10D21; after 13I1). Run `git` as described in
  *Talking to Git*, with an error if it is not installed, and check
  `git --version` once before the first other call. Move `run_git` and the
  errors `GitMissing` and `GitFailed` from `knapsac::file_access::git` into a
  top-level module `knapsac::git` with its own `GitError` in `knapsac::Error`, as the
  [conventions](../conventions.md#errors) describe; `git_command`'s
  environment and `check_remote` stay in file access. `git` is its own layer
  in the conventions' layout, after `manifest`, whose `GitUrl` it checks, and
  before `project`; the cache, the index and building use it. Check each URL as
  described in *URLs* before `git` runs, and pass `--end-of-options` before
  every URL, tag and branch in each call of `git`. List the tags of a
  repository and their commits with `git ls-remote --tags`, without downloading
  it. *Done when:* tests show the commits of lightweight and annotated tags, a
  repository without tags, a remote that does not exist, a missing `git`, that
  a stand-in `git` that reports 2.23 or output that is not a version gives the
  design's error before any other call, that `2.24.0`,
  `2.39.3 (Apple Git-146)` and `2.45.1.windows.1` are accepted, that
  `git --version` runs once per command, that
  each refused form of URL in *URLs* gives its error without running `git`,
  and that the arguments of every call of `git` that KnapSaC makes have
  `--end-of-options` before the URL.
- [x] 13I3: **Downloading a version** (10D4, 10D5; after 13I2). Make a source
  entry for a tag and its expected commit, as described in *Downloading a
  version*, and detect a moved tag. Also fetch a commit directly, and find the
  commit of a branch. *Done when:* tests show that a version already in the
  cache is used without contacting the remote, that a missing tag and a moved
  tag give errors that name the tag and the commits, that a failed download
  leaves no entry, no `tmp/<entry>` and no `tmp/<entry>.git`, that the entry has no `.git`, and
  that a commit and a branch are downloaded.
- [x] 13I6: **Reading the configuration of a version** (10D4, 10D5, 10D10, 10D20; after
  13I3, 12I1). Make a manifest entry as described in *Reading the configuration
  of a version*: fetch the commit without the contents of files, and read the
  root `KnapSaC.toml` and those of the packages in its `[packages]`, deciding
  whether each exists from the commit's tree with `git ls-tree`. Use the
  source entry instead if it exists. *Done when:* tests with a local repository
  show the files of a repository with one package and one with several, a
  package that is missing at a commit, that the source entry is used when it
  exists, that a failed fetch leaves no entry, that a `KnapSaC.toml` that the
  tree lists but that cannot be read, such as when the remote is gone after the
  fetch without contents, gives an error and leaves no entry, and that a `KnapSaC.toml`, a
  package's directory, or a directory on the way to it, such as `libs` for
  `libs/blas`, that is a symbolic link in Git makes the `KnapSaC.toml` not
  valid, as *Symbolic links in downloaded code* describes, with one
  `git ls-tree` call for each part of the path. The local remote must allow
  fetches with a filter (`uploadpack.allowFilter`).
- [x] 13D1: **A symbolic link in a manifest entry** (10D4, 10D20). The
  design says that a manifest entry records nothing for a `KnapSaC.toml`
  behind a symbolic link or of another type, so that a later read of the entry
  finds it missing, and the warning that skips the release can only name the
  link the first time. The user decided to make it simpler: such a file is
  always an error, also in a release, and no entry is made. Describe this in
  [the central cache](../../design/central-cache.md), under *Reading the
  configuration of a version* and *Symbolic links in downloaded code*, and in
  [versions and the lock file](../../design/versions-and-lock-file.md#versions-are-tags).
- [x] 13I4: **Dependencies from Git and from a path** (13D1, 10D3, 10D4, 10D5,
  10D10, 10D20; after 13I6). First make a `KnapSaC.toml` behind a symbolic
  link or of another type an error, as 13D1 describes: `Cache::manifest_tag`,
  `Cache::manifest_commit` and the reading of a source entry return it, no
  entry is made, and `ManifestFile` loses `SymbolicLink` and `WrongType`. Use the dependencies with `git`, `relative-path` and `absolute-path`
  that 12I1 reads, and apply the rule that only the project and its path dependencies may have
  path dependencies or dependencies on a branch or `rev`. A Git dependency's
  source code is `src/<repo-key>/<commit>/<dir>/`, where `<dir>` comes from the
  root `KnapSaC.toml` at that commit, and a path dependency is used where it is.
  *Done when:* tests show each kind of dependency, a package in the root and in
  a directory listed in `[packages]`, a package that moved between two
  versions, a listed directory whose `KnapSaC.toml` has another name, and the
  errors for a path dependency and a branch dependency of a Git package, and
  that a symbolic link or a submodule on the way to a `KnapSaC.toml`, also in a
  directory on the way, in Git and in a source entry, is an error that names
  the repository, the tag or commit and the path, for a release and for a
  dependency on a branch, and leaves no manifest entry. Also that
  a `KnapSaC.toml` that is not valid skips the release, but one that cannot be
  read because of a failure of the disk or the network is an error.
  Record use in `.used` whenever a command reads a source entry.
- [x] 13I5: **Managing the cache** (10D4, 10D8, 10D20; after 13I3, 12I4).
  Implement `knapsac cache list` and `knapsac cache clean` as the
  [design](../../design/command-line-interface.md#knapsac-cache-list)
  describes: the last use of each entry from the recorded use and the last
  access of module libraries, `--unused-days`, `--all` and `--dry-run`, the
  shared and the exclusive lock on `cache.lock`, renaming an entry into
  `tmp/` before deleting it, and removing the files in `locks/`. First check on macOS whether APFS updates the time
  of last access when a program loads a library, and record the result on the
  cache page. *Done when:* tests in a temporary cache show the list with the
  last use of each kind of entry, that a source entry used only to check
  module clashes counts as used, that `--unused-days` removes only older
  source and build entries with their use files, that `--all` removes every
  entry but keeps `cache.lock`, `version` and the directory `locks/`, that both
  remove the files in `locks/` and everything in `tmp/`, that `--dry-run`
  removes nothing, that the warning about build entries comes before anything is
  removed, that `cache clean` without `--unused-days` or `--all` exits with 2,
  that it waits for a process that holds the shared lock, and that a missing
  cache is not created.
  - [x] 13I10: **The commands** (after 13I3, 12I4). Everything of 13I5 but
    the check on macOS. *Done when:* the tests of 13I5's *Done when* pass.
  - [x] 13I11: **The last access on macOS** (stands alone). Check on macOS
    whether APFS updates the time of last access when a program loads a
    library, and record the result on the
    [cache page](../../design/central-cache.md#layout). It needs a Mac, which
    the sessions that ran 13I5 did not have. Nothing in the code depends on
    the result: where the time is not updated, a build entry only looks older.
    *Done when:* the cache page says whether APFS updates it, with the version
    of macOS and how it was checked.
- [x] 13I7: **The link check in Rust** (stands alone). Replace
  `dev/scripts/check_links.py`, which contains its own partial Markdown parser,
  with a Rust program that uses `pulldown-cmark`. First check whether the
  installed mdBook uses it too, and with which version and options, and use the
  same. Keep the rules that are described at the start of the script, which the
  user has agreed to. Make the program a separate package in `dev/`, so that its
  dependencies stay out of KnapSaC. Keep small example projects with their
  expected results in that package. They cover every rule, and things that must
  not be reported. Its `cargo test` runs the program on them. Add the package's
  formatting, Clippy and tests to `all_checks.py`, and change the link check's
  command there, in the procedures, the work instructions and the skills. Remove
  the script once the program gives the same results.
  *Done when:* the package's tests pass and cover every rule of the script, the
  program reports the same problems as the script on this repository and on a
  copy with a broken link and a broken anchor, `all_checks.py` runs the new
  checks, and no page or skill names `check_links.py` any more.
- [x] 13I8: **The minimum Rust version** (stands alone). `Cargo.toml` says
  `rust-version = "1.100"`, but no check builds with that version, while Cargo's
  resolver keeps dependencies at versions that support it. Add a check to
  `all_checks.py` that builds and tests KnapSaC with the toolchain of
  `rust-version`, read from `Cargo.toml`, with `--locked`. If that toolchain is
  not installed, the check did not run, as described in
  [all checks](../procedures/all-checks.md#the-checks). Keep 1.100, unless a
  dependency needs a newer version. Then ask the user, and record the reason in
  the [conventions](../conventions.md).
  *Done when:* `all_checks.py` runs the check and it passes, it reports that it
  did not run when the toolchain is missing, and it fails on a temporary change
  that uses a function of the standard library that is newer than
  `rust-version`.

- [x] **Full review** (*Procedures* in doc/dev/claude.md).

- [x] 13D2: **Only a cache is managed** (10D4, 10D8; review finding R2).
  `knapsac cache list` and `clean` use any existing directory as the cache,
  also one without `version`, and create `cache.lock` in it, so that a
  mistaken `KNAPSAC_HOME=$HOME` with `clean --all` would delete `~/tmp`,
  `~/locks/*` and every `~/src/<a>/<b>`. Describe on
  [the central cache](../../design/central-cache.md) and in
  [the command-line interface](../../design/command-line-interface.md) that a
  directory without `version` is no cache: `cache list` and `cache clean`
  treat it as an empty or missing cache (or give an error that says it is not
  a KnapSaC cache; choose one, recommended first), and create nothing in it.
- [x] 13I12: **Cleaning only removes what it should** (13D2; after 13I10).
  Review findings R1 and R2. `remove_empty_dirs` in `src/cache/manage.rs`
  only removes empty directories above the entries (`src/<repo-key>/`,
  `manifest/<repo-key>/`, `scan/<package-key>/<commit>/`, `scan/<package-key>/`,
  `build/<package-key>/<module>/`, `build/<package-key>/` and the top-level
  directories), never inside a kept entry. Apply 13D2 (*Only a cache is
  used* on [the central cache](../../design/central-cache.md)) to
  `Cache::open_without_creating`, `Cache::open` and `cache.lock`, with a
  `CacheError` for a directory that is not a KnapSaC cache. *Done when:* tests
  show that `clean --unused-days` keeps a source entry with a submodule's
  empty directory and a build entry with an empty directory unchanged; that
  `list`, `clean` and `Cache::open` on a directory without `version` that
  holds another file give that error and create and remove nothing in it;
  that `list` and `clean` on an empty directory, and on one with only
  `cache.lock`, `locks/version.lock` and `tmp/version`, create nothing; and
  that `Cache::open` creates the cache in both.
- [x] 13I13: **Less repetition in the cache** (stands alone; after 13I12).
  Review finding R3, with no change in behaviour: one table of entry kinds and
  their uses, which `manage` uses too, instead of `manage::Kind`; one
  `with_suffix` and one metadata helper that gives `None` for a missing path,
  in `cache/mod.rs`; one function that reads and checks `version`;
  `manifest::root_dir` used by `package`; and a `Git::run_bytes` that
  `Git::run` and `Git::read_file` build on. *Done when:* the repeated pieces
  that R3 lists are gone and all checks pass with the same tests.
- [x] 13I14: **`proptest` 1.12** (stands alone; after 13I13). Review finding
  R5. Update `proptest` to 1.12.0 with `cargo update`, and raise its
  requirement in `Cargo.toml`. *Done when:* `Cargo.lock` has proptest 1.12.0
  and all checks pass.

- [x] **All checks** (*Procedures* in doc/dev/claude.md).

- [x] **Wrap-up** (*Procedures* in doc/dev/claude.md).
