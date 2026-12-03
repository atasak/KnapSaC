# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

Open points of phase 12's steps. Their small decisions were approved.

- **12I4, exit code 130:** KnapSaC installs no handler for Ctrl-C, so the
  signal stops it, which a shell shows as 130 with nothing printed. Waiting for
  the program while it runs (`knapsac run`, 15I3) needs a handler, which needs
  `libc` or a crate such as `ctrlc`, a dependency for that step to decide.
- **12I5, `toml_edit` 0.25.21:** `Cargo.toml` asks for 0.25.21, and
  `Cargo.lock` also moves `toml_parser` from 1.1.5 to 1.1.7, where the fix is.
  The overflow: in 1.1.5, an array inside an inline table where a key belongs,
  as in `v = {[] a = [1]}`, closes once more in the recursion guard than it
  opens. Every such line raises the limit of 80 by one, so a deep array after
  many of them recurses until the stack overflows. A scratch program showed it
  with 0.25.15: 1000 such lines and a 1000-deep array abort a thread with a
  2 MB stack; with 0.25.21 even 100000 give the error. New tests
  `deep_nesting_after_invalid_inline_tables_is_an_error` in
  `configuration_test.rs` and `lock_file_test.rs` use 10000 lines and expect a
  syntax error on line 1. Check: the tests, and that the input is the right one
  (`ignore_to_value_close` in `toml_parser`'s `parser/document.rs`). 1.1.7 also
  limits the depth of dotted keys, which `toml_edit` already limited.
  `toml_edit` 0.25.21 and `toml_parser` 1.1.7 both have `rust-version = "1.85"`;
  no 1.85 toolchain is installed, so the build was not tried with it.
- **12I6, safe files, paths and Git in `init`** (findings R1, R2, R10).
    - *Files:* new `file_access::create_new`, which opens with
      `OpenOptions::create_new` (so it never follows a symbolic link) and, if
      writing then fails, removes the file it just made. `init` creates
      `KnapSaC.toml`, the source file and a new `.gitignore` with it, through
      a private `create_file`: `AlreadyExists` becomes `InitError::Exists`
      (also for a `KnapSaC.toml` that appears during the question, not
      `AlreadyAPackage`), and a file or directory goes into `Undo` only after
      it was created. A directory that appears during the question is the
      `FileAccess` error of `create_dir` (`AlreadyExists`), and is kept.
      `.gitignore` is read in `Plan::check` only to fail early if it cannot be
      read; `carry_out` reads it again, so the field `Plan::gitignore` is gone.
      The rewrite of an existing `.gitignore` still uses `file_access::write`.
    - *Paths:* `init` first replaces `options.dir` by `without_dots(dir)`
      (`.` and `..` removed as text), and `default_name` takes the base name of
      that path. The status line and errors now show this path.
    - *Git:* `GIT_VARIABLES` is split into `REPOSITORY_VARIABLES` (`GIT_DIR`,
      `GIT_WORK_TREE`, `GIT_COMMON_DIR`, `GIT_INDEX_FILE`,
      `GIT_OBJECT_DIRECTORY`, `GIT_ALTERNATE_OBJECT_DIRECTORIES`,
      `GIT_NAMESPACE`), removed in every build, and `TEST_GIT_VARIABLES`
      (`GIT_CEILING_DIRECTORIES`, `GIT_DISCOVERY_ACROSS_FILESYSTEM` and the
      `GIT_CONFIG*` ones), removed only without the feature, since the design
      uses the user's configuration in real use. Check this split.
    - *Verbose:* `file_access::repository_root(dir, output)` now takes an
      `&Output` and prints `Running git … -C <dir> rev-parse --show-toplevel`.
      New `testing::no_output()`, a quiet `Output` for tests; every existing
      call of `repository_root` in the tests passes it.
    - *Tests:* new in `init_test.rs`: `a_path_with_dots_is_read_as_text_also_when_a_part_is_missing`,
      and a file, a source file, a directory and a `.gitignore` change made in
      the `Ask` callback (`..._during_the_question_is_kept`); in
      `file_access_test.rs`: `create_new_does_not_overwrite` and
      `git_does_not_get_the_variables_that_name_a_repository`; in
      `tests/init.rs`: `git_does_not_use_git_dir_and_git_work_tree_from_the_environment`.
      Changed: `verbose_shows_the_call_of_git_init` is now
      `verbose_shows_the_calls_of_git` and expects the `rev-parse` line first,
      then `git init`, then the status line.
    - *Not tested:* the removal of the variables in a build with
      `real-directories`, which has no tests; `cargo clippy --release
      --features real-directories` passes.

## Review findings

Findings from the current design check or full review.
