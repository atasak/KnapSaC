# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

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
