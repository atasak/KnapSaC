# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

- **13I9, module layout.** The library's modules are in `src/file_access/`,
  `src/manifest/`, `src/project/`, `src/commands/` and `src/testing/`, moved
  with `git mv`; only `lib.rs`, `main.rs`, `output.rs` and `sac2c.rs` (and
  their test files) are left directly in `src/`. The new section *The modules*
  in the conventions gives the layers, and the glossary has *Manifest*. The
  same 224 unit tests, 3 tests of `main.rs`, 24 tests in `tests/` and 15
  documentation tests pass; only their paths changed. Check: `git diff -M
  HEAD~1 --stat`, the new `src/*/mod.rs`, and the conventions' section.
  Small decisions:
    - *Tests of `git.rs`* moved from `file_access_test.rs` into a new
      `file_access/git_test.rs`, following "tests of `foo.rs` in
      `foo_test.rs`": the six tests of remotes, the configuration, the
      repository root, a failed command and the repository variables, without
      changes. They share `Outside` and `assert_outside` of
      `file_access_test.rs`, which are now `pub(super)` (also `Outside`'s
      `path`, `new` and `join`).
    - *Tests of a `mod.rs`* are in `<dir>/<dir>_test.rs`, such as
      `project/project_test.rs`, rather than `mod_test.rs`. This is added to
      the test convention.
    - *`testing::proptest_config`* is `#[cfg(test)] pub(crate)`; its path in
      every `proptest!` block and in the conventions is
      `crate::testing::proptest_config::config()`. The module comment of
      `testing` names it without a link, because the link would be broken in
      `cargo doc`.
    - *`toml_reading`* is a private module of `manifest`, and its three
      functions are `pub(super)` instead of `pub(crate)`.
    - *`lib.rs`* writes the paths in `Error` in full, such as
      `manifest::configuration::ConfigurationError`, without a private `use`,
      which would make `crate::configuration` work again inside the crate.
      Its module comment lists the layers.
    - *Where `sac2c` and `testing` go in the layers:* `sac2c` is an area, after
      `project`, and `testing` is outside the layers, since only tests use it.
    - *A documentation link to a later layer* is kept: the module comment of
      `manifest::configuration` links to `project::library::find_modules`.
      The code of every module uses only earlier layers.
    - *Module comments* for the new `manifest/mod.rs` and `commands/mod.rs`,
      and a line in those of `project` and `file_access` on their submodules.
    - *The glossary* defines *Manifest* as `KnapSaC.toml`, as in a manifest
      entry, and says that `knapsac::manifest` also reads `KnapSaC.lock`.

- **13I1, layout and locking.** New module
  `knapsac::cache` (an area): `Cache::open` checks the location (absolute, no
  whitespace or forbidden character, error suggests `KNAPSAC_HOME`), creates it
  with its parents, takes the shared lock on `cache.lock` and checks
  `version`; `Cache::make_entry` follows *Making an entry*; `Entry` (source,
  manifest, scan, build), `Use`, `record_use`; `cache::keys` with
  `normalized_url`, `RepoKey`, `PackageKey` and `ShortHash`;
  `cache::location` and `cache::default_location`, which only the program's
  `Context::cache` reads (with `<test dir>/cache` as the default without
  `real-directories`). `file_access` gets `open_lock_file` and `touch`.
  Check: `src/cache/`, the test `two_processes_make_the_same_entry_once_and_both_use_it`,
  and `Context::cache` in `main.rs`. Your decisions:
    - *`rust-version` is 1.100*, the current Rust version, rather than 1.89,
      which `File::lock` and `File::lock_shared` need. The reason is in
      `Cargo.toml` and the conventions; 13I8 now names 1.100 (and no longer
      `proptest`'s 1.88).
    - *SHA-256 from the `sha2` crate* (0.11, without its default features
      `alloc` and `oid`), named in the conventions, rather than the
      hand-written module first made in this step, which is removed with its
      5 tests (FIPS 180-4 and NIST vectors). The test of `ShortHash` still
      checks the hash of `abc`.

  Small decisions:
    - *`version` is made like an entry* (`locks/version.lock`,
      `tmp/version`, rename), so that a process never reads it half written
      while another creates the cache. A private `EntryKind::Version`.
    - *The use files are created before the rename*, under the entry's lock,
      so that a visible entry always has them; they are removed if the rename
      fails. `record_use` creates a missing use file again. Asking for a use
      that the entry's kind does not record (such as `.compiled` of a source
      entry) panics, as a bug.
    - *`make_entry`* takes the caller's error type (`E: From<CacheError>`)
      and `activity`, the end of the waiting message, such as
      `downloads numerics 3147391d…`. Errors of the cleaning up after a
      failure are dropped in favour of the original error.
    - *The waiting message* is a status line, `Waiting for another KnapSaC
      process that <activity>`, so `--quiet` hides it. While opening, the
      activity is `removes entries from the cache`, since only
      `knapsac cache clean` takes the exclusive lock; for `version`, it is
      `creates the cache`.
    - *Two processes* are real processes: the test runs its own test binary
      again with the ignored helper test `entry_helper_process`, which adds
      the parent's test directory and makes the entry. The test makes the
      second process wait deterministically (marker files `started` and
      `go`) and checks its message.
    - *Keys:* only ASCII letters count as letters in the readable part, so
      `Zürich` gives `z_rich`. A URL without a path, such as
      `https://example.org/`, gives an empty readable part, `-<hash>`. The
      user and port of a `<scheme>://` URL keep their case. After `.git`, a
      trailing `/` is removed again, so `x/.git` is the same as `x`.
    - *`Cache::open` also refuses a relative location*, and
      `cache::location` refuses a relative `KNAPSAC_HOME` (also an empty one).
    - *Fixes for the new MSRV:* raising `rust-version` turns on Clippy lints
      for let chains and `as_chunks`; `file_access::git::local_remote_path`
      now uses a let chain (no change in behaviour).

- **13I2, listing versions.** New layer `knapsac::git` (`src/git.rs`, after
  `manifest`, in the conventions and `lib.rs`): `GitError` (`Missing`,
  `Failed`, `TooOld`, `UnexpectedOutput`, `FileAccess`) in
  `knapsac::Error::Git`; `Git`, the `git` of one command, with `command`,
  `run` (checks `git --version` once before its first other call),
  `repository_root` and `list_tags`, which returns `Tag { name: RefName,
  commit: Commit }` sorted by name; and `run_git`, which no longer is in
  `file_access`. `FileAccessError` loses `GitMissing`, `GitFailed` and
  `details()`. `knapsac init` now runs `git` through `Git`. Check:
  `src/git.rs`, `src/git_test.rs` (12 tests, among them the stand-in `git`
  that logs its calls), and `src/file_access/git.rs`. Small decisions:
    - *`repository_root` moved to `Git`*, because it runs `git` and gives
      `Missing` and `Failed`, which a module of `file_access` can no longer
      make. Its file-access parts stay as `file_access::git::
      limit_repository_search` (resolves the directory, sets
      `GIT_CEILING_DIRECTORIES`) and `check_repository_root`
      (`RepositoryOutside`).
    - *`git_command_with(program)`* in `file_access::git` makes the command
      for another program than `git`; `git_command()` stays for `git`. A
      stand-in is given with `Git::with_program`, so tests never change
      `PATH`.
    - *`Git::command` adds the settings of "Talking to Git"*:
      `-c core.autocrlf=false -c core.eol=lf -c submodule.recurse=false`,
      `GIT_LFS_SKIP_SMUDGE=1`, and `GIT_TERMINAL_PROMPT=0` unless
      `with_terminal(true)` (default: no terminal; no command lists tags yet,
      so `main.rs` does not set it).
    - *`ls-remote` gets `--git-dir=/dev/null`*, which is no repository, so
      that `git` does not use the repository (and its settings, such as
      `insteadOf`) of the directory that KnapSaC runs in, following "every
      command gets an explicit `--git-dir`". Git then runs without a
      repository (checked with Git 2.56.1).
    - *The version check* accepts `git version <major>.<minor>` with any
      suffix, as the design says; one variant `TooOld` with the design's
      message also covers output that is not a version. It is printed with
      `--verbose`, like every call. A number too large for `u64` counts as
      new enough.
    - *A line of `ls-remote` that is not `<commit>\trefs/tags/<tag>[^{}]`*,
      with a valid commit and ref name, is the error `UnexpectedOutput`,
      rather than being skipped.
    - *Variant names* `GitError::Missing` and `GitError::Failed` instead of
      `GitMissing` and `GitFailed`.
    - *Refused URLs:* `list_tags` takes a `GitUrl`, so a refused form cannot
      reach `git`. The test checks each form's `Refusal` and that the
      stand-in never ran, and also that a non-local URL and a path outside
      the test directories are refused by `check_remote` before the version
      check.
    - *`TestDir::tag`* makes a lightweight or annotated tag of `HEAD`.
  Changed tests: `verbose_shows_the_calls_of_git` in `tests/init.rs` expects
  4 lines, the first `git --version` (the design requires the check). The
  tests of the repository root and of a failed command moved from
  `file_access/git_test.rs` to `git_test.rs`, using `Git`;
  `git_leaves_out_the_user_s_configuration` now runs `git_command` directly
  with `limit_repository_search`, since `file_access` cannot use `run_git`.
  Other tests only changed their paths.

- **13I3, downloading a version.** New private module `cache::download`
  (`src/cache/download.rs`) with `Cache::download_tag(git, url, tag, commit,
  package, output)` and `Cache::download_commit(git, url, commit, output)`,
  which make `src/<repo-key>/<commit>` through `make_entry` with the four
  `git` calls of *Downloading a version* (`init --bare`, `fetch --depth 1
  --no-tags`, `rev-parse FETCH_HEAD^{commit}`, `checkout --force` into
  `tmp/<entry>`). `Git` gets `init_bare`, `fetch_tag` (`None` for a missing
  tag), `fetch_commit`, `checkout` and `branch_commit` (`git ls-remote
  --end-of-options <url> refs/heads/<branch>`). `CacheError` gets
  `MovedTag`, `MissingTag`, `OtherCommit` and `Git`, and `details()`, which
  `knapsac::Error::details` now uses. Check: `src/cache/download.rs`,
  `src/cache/download_test.rs` (8 tests), the new methods in `src/git.rs`
  and their 3 tests in `src/git_test.rs`. Small decisions:
    - *Messages:* ``the tag `v1.0.0` of <url> points to <found> instead of
      <expected>; `knapsac update numerics` accepts the new commit`` and
      ``the tag `v1.1.0` of <url>, at <expected>, no longer exists; `knapsac
      update numerics` chooses another version``. `GitError::MissingBranch`:
      ``<url> has no branch `dev` ``.
    - *A missing tag is recognized by `git fetch`'s English text*
      `couldn't find remote ref refs/tags/`, with `LC_ALL=C`, as
      `repository_root` does; there is no extra `ls-remote` call.
    - *`download_commit` also checks `FETCH_HEAD`*, and a different commit is
      `CacheError::OtherCommit`. A commit that the remote does not have is a
      `GitError::Failed` of the fetch.
    - *The waiting message* is `downloads <url> <first 8 digits>…`.
    - *`tmp/<entry>` is created before `checkout`*, and `<g>` and `<t>` are
      checked with `file_access::check_path` before `git` writes there. `git
      init --bare` is run as the design writes it, without `--template=`.
    - *`branch_commit` only takes the line whose ref is exactly
      `refs/heads/<branch>`*, since `ls-remote` also lists longer refs that
      end in the pattern; a line that cannot be read is `UnexpectedOutput`.
    - *Tests:* a moved tag is made by committing on top of `HEAD` in the bare
      remote and moving the tag with `tag --force`; "used without contacting
      the remote" removes the remote and checks that a logging stand-in
      `git` never ran (not even `--version`). The helpers `stand_in`, `calls`
      and `rev_parse` of `git_test.rs` are now `pub(crate)` for
      `download_test.rs`.
- **13I6, reading the configuration of a version.** New public module
  `cache::manifest` (`src/cache/manifest.rs`) with `Cache::manifest_tag(git,
  url, tag, commit, package, output)` and `Cache::manifest_commit(git, url,
  commit, output)`, which return a `Manifest`: `root()`, and `file(dir)` for
  each directory that the root's `[packages]` lists, each a `ManifestFile`
  (`Contents(bytes)`, `Missing`, `SymbolicLink(part)`, `WrongType(part)`).
  They read the source entry if it exists, else the manifest entry if it
  exists, else make `manifest/<repo-key>/<commit>` through `make_entry` with
  the `git` calls of *Reading the configuration of a version*. `Git` gets
  `init_partial` (`init --bare` and the five `config` calls),
  `fetch_tag_without_contents`, `fetch_commit_without_contents` (`fetch
  --depth 1 --filter=blob:none … origin`), `tree_mode` (`ls-tree`) and
  `read_file` (`cat-file -p`). Check: `src/cache/manifest.rs`,
  `src/cache/manifest_test.rs` (17 tests), the new methods in `src/git.rs`.
  Small decisions:
    - *A root `KnapSaC.toml` that is not valid* (not UTF-8, or rejected by
      `Configuration::parse`) is stored as it is, and no package files are
      read, since `[packages]` is unknown; 13I4 skips such a version anyway.
      The files are kept as bytes, and parsed again by the caller.
    - *`WrongType`* covers every part that is not what it must be: a file or
      a submodule on the way, or a directory or submodule as `KnapSaC.toml`.
      A missing part is `Missing`. Reading a source entry uses the same walk
      with `symlink_metadata`.
    - *`tree_mode` sets `GIT_LITERAL_PATHSPECS=1`*, so that a directory from
      `[packages]` with `*` or `:(…)` is not read as a pattern. More than one
      line, or a line without a numeric mode before a tab, is
      `UnexpectedOutput`.
    - *`read_file` returns the bytes as they are*; `run_git` now calls a new
      private `run_git_bytes`.
    - *The tag and commit checks of 13I3* moved into `download::check_tag`
      and `check_commit`, which both kinds of entry use; `fetch` now calls
      `fetch_from(git_dir, options, remote, what)`. No behaviour changed.
    - *`.used` is not set* when the files are read from a source entry:
      13I4 records that.
    - *The waiting message* is `reads the configuration of <url> <first 8
      digits>…`.
    - *Tests:* remotes with symbolic links are committed from a work tree
      with real links (`std::os::unix::fs::symlink`), and allow fetches with
      a filter. "The remote is gone after the fetch" uses a stand-in `git`
      that removes the remote before `cat-file`; this also shows that the
      fetch had no contents. The test of an unreadable file in a source
      entry (mode 000) returns early when it runs as root.
- **13I5, managing the cache (done as 13I10 and 13I11).** New public
  module `cache::manage` (`src/cache/manage.rs`): `Cache::open_existing`
  (shared lock) and `Cache::open_for_removal` (exclusive lock), which return
  `None` for a missing cache and never create it; `Cache::entries()`, a
  `Vec<Listed>` (`kind: Kind`, `path`, `last_use: Option<SystemTime>`,
  `size`) in the order of the list; `Cache::remove(entries)`; `day(time)`
  and `Listed::unused_for(days, now)`. New command module `commands::cache`
  (`src/commands/cache.rs`) with `list(root, unused_days, output)` and
  `clean(root, Selection, dry_run, output)`, which return the text for
  standard output, and `format_size` and `format_date`. `main.rs` gets
  `knapsac cache list` and `knapsac cache clean`, with an `ArgGroup` that
  needs exactly one of `--unused-days` and `--all` (exit 2 otherwise), and
  `Context::cache()` is now used. `Output` gets `note(text)`, a line without a
  verb that `--quiet` leaves out, for `Cache: <path>`. Check:
  `src/cache/manage_test.rs` (11 tests), `src/commands/cache_test.rs`
  (9 tests), `tests/cache.rs` (5 tests), `knapsac cache clean --help`.
  Small decisions:
    - *Split:* the check of APFS on macOS needs a Mac, which this session did
      not have, so 13I5 is split into 13I10 (everything else, ticked) and
      13I11 (the check, done later; see its entry below).
    - *Days are in UTC*, without a dependency for the local time zone: the
      date in the list, and `--unused-days <n>`, which removes an entry when
      today's day minus the day of its last use is more than `n`, so
      `--unused-days 0` removes everything not used today.
    - *The module libraries* of a build entry are the files at any depth
      whose names start with `lib<module>Mod`; the tree and `build.toml` do
      not count.
    - *Fallback:* a source or build entry without any of its use files (only
      if they were removed by hand) has the time of change of the entry
      itself as its last use.
    - *Size* is the sum of the lengths of the files, without directories and
      without following links. Below 1 KiB it is shown as `<n> B`, else with
      one decimal in KiB, MiB, GiB, ….
    - *Order:* entries with a use by time, oldest first, then manifest, scan
      and the index; ties by path. `1 entry` but `2 entries`, and `1 build of
      modules` in the warning.
    - *An empty or missing cache* is listed as `Total: 0 entries, 0 B`, after
      `Cache: <path>`. `cache clean` without a cache prints
      `Removed 0 entries, 0 B`.
    - *`--dry-run`* prints `Cache: <path>` first, then the warning, then the
      list on standard output. It still takes the exclusive lock, as the
      design says for `cache clean`.
    - *Opening without creating* checks the location's characters and
      `version` as `Cache::open` does, but a cache without `version` is used
      and `version` is not written.
    - *Removal:* `tmp/` is removed first and at the end (the directory too),
      and so are the directories in `src/`, `manifest/`, `scan/` and `build/`
      that are empty afterwards, so `--all` leaves only `cache.lock`,
      `version` and `locks/`. Use files whose entry is missing, which an
      interrupted removal leaves, are removed too, also with
      `--unused-days`. Everything inside `locks/` goes, also its
      subdirectories.
    - *Standard output* is written by `main.rs`'s `print_result`; a failed
      write is a `FileAccessError::Io` on `standard output`, instead of the
      panic of `print!` on a closed pipe.
    - *Tests:* times are set with `File::set_modified` and `set_times`. The
      tests of `clean` ignore a first line `Waiting for another KnapSaC
      process that uses the cache`: a `git` that a parallel test starts gets
      a copy of every open file until it runs, also of a `cache.lock` that
      the test has just closed, so the exclusive lock can wait for a moment.
      **Finding for the user:** the same can happen in KnapSaC itself later,
      when one thread starts `git` or `sac2c` while another closes a lock,
      such as an entry's lock during a parallel build; it only delays, but
      prints `Waiting`.
- **13I4, dependencies from Git and from a path.** First 13D1: a symbolic
  link, a submodule, or another part that is not what it must be on the way
  to a `KnapSaC.toml` is the new `CacheError::NotAllowedOnTheWay { url,
  revision, part, found: PartKind }`, from `manifest_tag`, `manifest_commit`
  and the reading of a source entry, and leaves no entry; `ManifestFile` has
  only `Contents` and `Missing`. New in `cache`: `Revision` (`Tag { tag,
  commit }` or `Commit`, shown as `blas-v1.4.0 (3147391d)` or the full
  commit), `PartKind` and `Unversioned`, and the public module
  `cache::package` (`src/cache/package.rs`) with `Cache::git_package(git,
  url, revision, name, output) -> Lookup` (`Found(GitPackage { url,
  revision, dir, package })` or `NotInVersion(reason)`, whose `Display` is
  the reason for the warning that 14I1 prints) and `Cache::git_source(git,
  package, output)`, which downloads the version, records `.used`, and
  returns `src/<repo-key>/<commit>/<dir>`. A Git package with a path
  dependency or one on a branch or `rev` is `CacheError::UnversionedDependency`.
  New public module `project::dependency` (`src/project/dependency.rs`) with
  `path_package(declared_in, name, path) -> PathPackage { dir, package }` and
  its error `DependencyError` (`NoFile`, `OtherName`, `Configuration`,
  `FileAccess`), which is `knapsac::Error::Dependency`. Reading a source
  entry for its `KnapSaC.toml` files now records `.used`. Check:
  `src/cache/package_test.rs` (11 tests), `src/project/dependency_test.rs`
  (5 tests), the changed tests in `src/cache/manifest_test.rs`, and the new
  sentence in *Symbolic links in downloaded code* on the cache page.
  Small decisions:
    - *The messages* of the other kinds of parts, which the design does not
      give: `is a file, but must be a directory on the way to a KnapSaC.toml`,
      `is a directory, but a KnapSaC.toml must be a file`, and `is neither a
      file nor a directory, …`. A commit without a tag is named in full in
      every message.
    - *The messages of `UnversionedDependency`*: `fft in <url> at v1.0.0
      (3147391d) has a path dependency on utils; only the project and its path
      dependencies may have path dependencies`, and `… depends on fft on the
      branch main; only the project and its path dependencies may depend on a
      branch or a commit` (`at the commit <commit>` for `rev`). Only the first
      such dependency, in the order of names, is reported.
    - *A listed directory whose `[package]` has another name, or none,* is
      `NotInVersion::OtherName`, not an error, as "`[packages]`" says ("the
      package is not in that commit"). The other reasons are `NoRootFile`,
      `RootNotValid`, `NotListed`, `NoFile` and `NotValid`; not valid is
      `Invalid::NotUtf8` or `Invalid::Configuration(error)`.
    - *What is left for 14I1:* choosing the tag, which form of tag skips
      with or without a warning, and turning `NotInVersion` into an error for
      a dependency on a branch or a `rev`, where there is no other version.
      `git_package` only finds the package at the revision it is given; for a
      branch, the caller asks `Git::branch_commit` first.
    - *A path dependency*: `declared_in.join(path)`, so an absolute path
      replaces it; the path is not normalized, so `project/../utils` stays as
      it is. A missing directory and one without `KnapSaC.toml` are both
      `NoFile`. A `[package]` with another name, or none, is `OtherName`,
      since the key must equal the package's name.
    - *Tests changed:* the 13I6 tests of links and of the wrong type now
      expect the error, with no manifest entry (`a_symbolic_link_…_is_an_error`,
      `a_file_on_the_way_or_a_directory_at_the_end_is_an_error`, now two
      cases, since the first error stops). `the_source_entry_is_used_when_it_exists`
      lost its link to `fft` (which is now an error) and also checks `.used`.
      The test helper `remote` now builds on `add_version`, which commits a
      further version, with submodules made by `git update-index --cacheinfo
      160000,…`.
    - The 13I6 entry above still mentions `SymbolicLink` and `WrongType`,
      and `.used` as left for 13I4; both are done by this step.
- **13I8, the minimum Rust version.** `all_checks.py` has the new check
  "rust version", after "tests": `rustup run <toolchain> cargo test --locked
  --target-dir target/rust-version`, with a toolchain whose rustc has the
  `rust-version` of `Cargo.toml` (1.100). Without one, the check is "not run",
  with rustup's errors and the versions found. The row in
  [all checks](procedures/all-checks.md#the-checks) and its sentence on "not
  run" say this. `rust-version` stays 1.100: every dependency builds with it.
  Shown: it passes with `stable` (rustc 1.100.1); with `rust-version` 1.99
  put in, it is "not run" (`no toolchain with rustc 1.99 (1.99: error:
  toolchain '1.99-x86_64-unknown-linux-gnu' is not installed; stable: rustc
  1.100.1)`); and with a temporary `std::thread::sleep_until` in `main`, it
  fails with `E0658: use of unstable library feature`. Check:
  `matching_toolchain` and `prepare_rust_version` in `dev/scripts/all_checks.py`.
  Small decisions:
    - *Which toolchain:* by your decision, 1.100 is not installed. The check
      tries the toolchain named after `rust-version`, then `stable`, and takes
      the first whose `rustc --version` has the version's numbers; a number
      that `rust-version` leaves out is free, so 1.100 accepts 1.100.1 (a
      patch release adds nothing to the standard library), while 1.100.0
      would not. Once stable moves past 1.100, the check is "not run" until
      `rustup toolchain install 1.100 --profile minimal` is run.
    - *The newer function:* stable is 1.100 itself, so no function of a later
      stable release can be used; `std::thread::sleep_until` is still
      unstable in 1.100 (and in nightly 1.102). As a result, the build, Clippy
      and the tests failed on it too; the check only differs from them once
      stable is newer than `rust-version`.
    - *The command in the log and the table* is decided when the check runs,
      by a new field `prepare` of `Check` (replacing the stash's `blocked`),
      which returns the command or why it cannot run. A check that did not
      run shows the command with `<toolchain with rustc 1.100>` in its log.
- **13I11, the last access on macOS (13I5 is now ticked).** Your run of
  `dev/experiments/13I11-macos-last-access.sh` on macOS 15.7.9 (24G830, APFS
  volume `Data`, which also holds `~/Library/Caches`, mounted without
  `noatime`) shows that APFS updates the time of last access each time a
  library is loaded, by a program linked through an rpath and by `dlopen`, in
  all three scenarios (recent, a day old, older than the last change), and
  also on a second load seconds later. Reading with `cat` updates it only
  when it is older than the last change (once). The output is sound: the
  three `none` controls are unchanged, and every load printed the library's
  path and exit 0. The cache page (*Layout*, the paragraph on the last access)
  now says this, with the version and the script. No code changed. Check: the
  paragraph in `doc/design/central-cache.md`, and the output's *Summary*.
  Small decisions:
    - *The script is named in code, without a link*, since the script is
      outside the book in `doc/`.
    - *The behaviour of `cat`* is recorded in one sentence too, because it
      shows that loading, not reading, is what updates the time.
- **13I12, cleaning only removes what it should.** Review findings R1 and
  R2. `remove_empty_dirs` in `src/cache/manage.rs` now takes the number of
  levels above the entries (1 for `src/` and `manifest/`, 2 for `scan/` and
  `build/`), and only removes those directories and the top-level ones when
  they are empty, never anything inside an entry. 13D2 is applied: a private
  `root_kind` in `src/cache/mod.rs` finds out whether the location is a cache
  (has `version`), may become one, or is something else, before anything is
  created. `Cache::open` gives the new `CacheError::NotACache` for the last,
  and creates the cache in the other two; `Cache::open_existing` and
  `open_for_removal` give `None` without taking a lock for a location that may
  become a cache, the error for any other directory, and now require
  `version` (a cache without it is no longer used). Check: `root_kind` and
  `holds_only` in `src/cache/mod.rs`, `remove_empty_dirs` in
  `src/cache/manage.rs`, the 4 new tests at the end of
  `src/commands/cache_test.rs` and the new test
  `a_directory_that_is_not_a_cache_is_an_error` in `tests/cache.rs`. No test
  was changed or removed. Small decisions:
    - *"Only" means "nothing but"*: `locks/` that is empty, and `tmp/` that is
      empty, also count as what creating a cache makes, since an
      interruption between creating the directory and the file leaves them.
      The parts must be of the right kind, without following symbolic links:
      `cache.lock`, `locks/version.lock` and `tmp/version` files, `locks/` and
      `tmp/` directories. A name that is not UTF-8 makes the directory not a
      cache. The location itself may be a symbolic link to a directory.
    - *A location that is a file*, not a directory, gives the file system's
      error (``cannot read the metadata of `<location>/version` ``), not
      `NotACache`, whose message says that it holds other files. Nothing is
      created either way.
    - *A path that is gone* between reading a directory and its metadata is
      left out, so a process that finishes creating the cache at the same
      time does not cause an error.
    - *`metadata_if_exists` moved* from `manage.rs` to `cache/mod.rs`, which
      now uses it too (13I13 makes it the only such helper).
    - *Tests:* a `tree` helper lists every path with the contents of each
      file, to show that nothing changed. The kept entries are a new source
      entry with an empty `lib/submodule/`, and the build entry of `fill`
      with an empty `tree/empty/` added after it was made. A directory with
      `cache.lock`, `locks/version.lock` and `tmp/version` plus one other
      file (at the top, in `locks/` or in `tmp/`) is shown to be no cache
      too.
- **13I13, less repetition in the cache.** Review finding R3, with no change
  in behaviour. `manage::Kind` is gone: the public `cache::EntryKind`
  (`Source`, `Build`, `Manifest`, `Scan`, `Index`, in the old order of
  `Kind`) with `EntryKind::uses()` is the one table of kinds and their uses,
  used by `Entry`, `use_path`, making an entry, listing and removing;
  `Listed::kind` is an `EntryKind`. One private `with_suffix(path, suffix)`
  and one `metadata_if_exists` in `src/cache/mod.rs`, on which `exists`,
  `remove` and `DirTree::kind` in `manifest.rs` now build. One
  `Cache::check_version` reads and checks `version`, for `Cache::open` and
  `open_without_creating`. `package::find` uses `manifest::root_dir`
  (now `pub(super)`). `Git::run` and `Git::read_file` build on a new private
  `Git::run_bytes`. Check: the diff of the step's commit. Tests: only
  `src/cache/manage_test.rs` changed, its import and `Kind::…` to
  `EntryKind::…`, the moved type's new path and name; all other tests are
  unchanged and pass. Small decisions:
    - *The name `EntryKind`* for the public type, which was the private
      enum's name in `cache`; plain `Kind` would be unclear next to
      `PartKind` and `RootKind`. It is not in the design or the glossary.
    - *The file `version`* has no kind: `Entry::kind` is an
      `Option<EntryKind>`, `None` for `version`, so that the public enum has
      no variant that only the cache itself uses. A use asked of it panics
      with `` `version` does not record … `` (it never is asked).
    - *`Use::extension` became `Use::suffix`*, with the dot (`.used`), so
      that the use files and the other suffixes (`.git`, `.cwd`, `.lock`)
      go through the same `with_suffix`.
    - *A listed entry has a last use* exactly when its kind records uses
      (`uses()` is not empty), instead of a second match on the kinds.
    - *`root_kind`*, which follows a symbolic link at the location, shares
      the test for a missing path through a private `none_if_missing`, which
      `metadata_if_exists` also uses.
    - *`Git::run_bytes` is private*, as `run_git_bytes` was; `run_git` stays
      for the setup of tests and the version check.
- **13I14, `proptest` 1.12.** Review finding R5. The requirement in
  `Cargo.toml` is `1.12.0`, and `cargo update --package proptest --precise
  1.12.0` changed only proptest and what it brings with it. In `Cargo.lock`:
  proptest 1.11.0 → 1.12.0, bit-set 0.8.0 → 0.11.1, bit-vec 0.8.0 → 0.10.2,
  rand 0.9.5 → 0.10.4, rand_core 0.9.5 → 0.10.1, rand_xorshift 0.4.0 → 0.5.0,
  getrandom 0.3.4 → 0.4.3, r-efi 5.3.0 → 6.0.0; new chacha20 0.10.2 and
  core_detect 1.0.0 (proptest's own generator, instead of rand_chacha
  0.9.0, ppv-lite86 0.2.21 and zerocopy(-derive) 0.8.66, which are gone);
  wasip2 1.0.1 and wit-bindgen 0.46.0 are gone, and with zerocopy-derive the
  second `syn` (2.0.119), so `syn` 3.0.10 is the only one. Also new in the
  lock, but not built: borsh 1.8.1, borsh-derive 1.8.1, bytes 1.12.2,
  cfg_aliases 0.2.2, once_cell 1.21.4, proc-macro-crate 3.5.0 (on the same
  `toml_edit`) and serde 1.0.229. They are optional dependencies of bit-vec
  0.10 that Cargo records although no feature turns them on (`cargo tree -i
  borsh --target all -e all` prints nothing). No other dependency changed.
  No code or test changed; `cargo build`, `cargo clippy --all-targets -- -D
  warnings` and `cargo test` pass. Check: `git diff HEAD~1 -- Cargo.lock`.

## Review findings

Findings from the current design check or full review.
