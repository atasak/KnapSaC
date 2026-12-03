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
    - *`file_access::git`* holds `check_remote` and its `local_remote_path`,
      the two lists of variables, `git_command`, `run_git`, `git_failed` and
      `repository_root`, unchanged. It uses the private `test_dirs`,
      `checked` and `check_path` of its parent. `FileAccessError`, with
      `GitMissing` and `GitFailed`, stays in `file_access` until 13I2.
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
    - *The package's name is a parameter of `download_tag`*, only for the
      suggestion `knapsac update <name>` that the design gives for a moved or
      missing tag; a source entry itself belongs to the repository. The
      expected tag is a boxed `cache::ExpectedTag { url, tag, commit,
      package }` in both errors, because five fields made `knapsac::Error`
      larger than Clippy's `result_large_err` allows.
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
    - *Fix of a flaky test setup:* with more tests that run stand-ins,
      `git_test` failed now and then with "Text file busy": a child that
      another thread forks holds the script's open write handle until it
      runs its program. `TestDir::program` now writes the file with `sh`
      (`printf` and `chmod 755`), so this process never has it open. Eight
      runs in a row passed.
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
    - *A symbolic link is only known when the entry is made.* The design says
      that the entry records nothing for such a file, so a later read of the
      entry gives `Missing` instead of `SymbolicLink`. A release is skipped
      either way, but the warning of 13I4 can only name the link the first
      time. **Finding for the user:** keep this, or record the link in the
      entry (a change of the cache's format, so a design decision), or have
      13I4 tell the two apart otherwise.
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

## Review findings

Findings from the current design check or full review.
