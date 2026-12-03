# Phase 12: configuration and lock files

This phase reads and writes `KnapSaC.toml` and `KnapSaC.lock`. It has no design
steps or design check, because [phase 10](../done/phase-10.md) designs it. The steps are a
starting point, which phase 10 revises. It adds a *Done when* to each step.

- [x] 12I1: **The configuration file** (10D3, 10D5, 10D9, 10D10, 10D18, 10D19,
  10D21, 3D8; after 3I4, 3I8, 3I7).
  Read `KnapSaC.toml` into a data model, with `[package]`, `[packages]`,
  `[library]` with `dirs` as a string or a list, `[[executable]]` with its `profile`, `[profile.<name>]` and the
  three kinds of dependencies,
  including `branch` and `rev`, and check the rules of
  the [design](../../design/configuration-file.md#general-rules). Return clear
  errors for invalid files, with the line and the field, also for unknown fields.
  Test each example in the design, and add a property test that checks that
  reading any input never panics. Check each `git` against the allowed
  [URLs](../../design/central-cache.md#urls), that `rev` is a full commit, which
  is made lowercase, and that `branch` is a valid ref name.
  Finding the library's modules on disk is part of this step: the `.sac` files
  of each directory in `dirs`, also in subdirectories, and the listed `.sac`
  files, in one flat set named after the files, without following symbolic
  links, with the rules for module names. *Done when:* every example
  and rule in the design has a test that passes, including a file for each
  error, among them a `git` that starts with `-`, one with `ext::`, an `http`
  URL, an scp-like URL whose host starts with `-`, a relative path, a `rev`
  that is not 40 or 64 hexadecimal digits, a `branch` such as `a..b` or `x:y`,
  a `.sac` file whose name is not a
  module name, a package and a dependency called `exec` (while an executable
  called `exec` is accepted), a symbolic link and a FIFO in the library's directories, an
  entry of `dirs` and a `main` that are symbolic links, entries of `dirs`
  that overlap, an empty list, an entry that is a file without `.sac`, an
  entry with `..`, a directory in `dirs` that is or contains `target/` or
  `.git/` or a subdirectory with a `KnapSaC.toml`, two files `Foo.sac` in
  different subdirectories, modules `Foo` and `foo`, a `main` in the library,
  and a `[package]` without a library or an executable; and tests show that a
  module in a nested subdirectory is named after its file alone, and that a
  `README.md` and a header in a library directory are left out, and that a
  `rev` with capital letters is read as the same commit in lowercase.
- [x] 12I2: **The lock file** (10D5, 10D10, 10D21, 3D8; after 12I1). Read and write
  `KnapSaC.lock` with the
  [fields](../../design/versions-and-lock-file.md#fields) of the design, for the
  project, packages from the index and from Git with a version, a branch or a
  `rev`, and path dependencies. Write it sorted, through `.KnapSaC.lock.tmp`,
  which is renamed, and remove a leftover of it first. Check every field when it is read, as in
  [checks when it is read](../../design/versions-and-lock-file.md#checks-when-it-is-read).
  *Done when:* tests show that the example in the design is read and
  written back unchanged, a property test checks that writing and reading any
  lock file changes nothing, that the same packages in another order give the same
  file, that a lock file with another `version` or one that cannot be read gives
  the errors of the design, that an interrupted write leaves the old file, that
  a leftover `.KnapSaC.lock.tmp` is removed and the file is written,
  and that each failed check gives an error that names the package and the
  field: a name that breaks the rules, also in `dependencies`, a `git` that is
  refused, a `commit` with 39 digits or a capital letter, a `dir` with `..`, a
  leading `/` or an empty part, a `tag` that does not give its `version`, and a
  `tag` and a `branch` that are not valid ref names, such as `a..b` or `x:y`, a
  `source` other than `index` and `git`, a package from the index with a
  `branch` or without a `version`, a `version` without a `tag`, a path
  dependency with a `commit`, the project with a `git`, an entry without
  `dir`, and an unknown field.
- [x] 12I4: **The rules of every command** (10D8, 10D21, 3D8; after 3I4, 3I7). Set up the
  program's commands and the rules of the
  [command-line page](../../design/command-line-interface.md): the global
  options `--quiet`, `--verbose`, `--color`, `--sac2c` and `--version`,
  [finding `sac2c`](../../design/building-and-running.md#finding-sac2c) through
  `--sac2c`, `KNAPSAC_SAC2C` and `PATH` only for a command that calls it, finding the project
  in the current or a parent directory, status lines and the form of errors and
  warnings on standard error, and the exit codes 0, 1, 2 and 130. The commands
  themselves come in their own steps. *Done when:* tests show the output of
  `--version`, without the version of `sac2c`'s table, which 15I6 adds, that
  `--sac2c` takes precedence over `KNAPSAC_SAC2C` and that over `PATH`, that a
  name without `/` is looked up in `PATH`, also in a directory outside the test
  directory, and a relative path is relative to the current directory, the design's two errors for a `sac2c` that is not
  found, and that a command that does not call `sac2c` works without one, that `--quiet` hides status lines but not warnings, that
  `--quiet` with `--verbose` is an error, that `--color never` and `NO_COLOR`
  give no colours, that the nearest `KnapSaC.toml` is found from a
  subdirectory and its absence gives the error that suggests `knapsac init`,
  that `knapsac` without a command and an unknown option exit with 2, and that
  an error exits with 1.
- [x] 12I3: **`knapsac init`** (10D3, 10D16, 10D18, 3D11; after 12I1, 12I4, 3I7). Make a directory into
  a new project, as the
  [design](../../design/configuration-file.md#knapsac-init) describes: its
  options, the files with and without `--lib`, with `[library]` and
  `dirs = "src"` for `--lib`, `git init` and `.gitignore`, the
  question for a directory that is not empty, and the clean-up after a failure.
  Test it in a temporary directory: a new directory with missing parents, an
  empty and a non-empty directory, both answers and `--existing-project`, no
  terminal with and without `--existing-project`, an existing `KnapSaC.toml`,
  an existing `src/main.sac`, an existing `src/` directory, a directory inside
  a Git working tree, an invalid name, the name `exec`, and a failed
  `git init`. Test `.gitignore`: a new one only after `git init`, and `/target/`
  added once to an existing one after `git init`, inside a working tree and
  with `--no-git`. Test the clean-up after a failed `git init`: files and
  directories that existed before are unchanged, an existing `.gitignore` has
  its old contents, and a `.git` that existed before but that `git` did not see
  as a working tree is kept.
  *Done when:* these tests pass, and `knapsac build` is not needed for them.

- [x] **Full review** (*Procedures* in doc/dev/claude.md).

- [x] 12I5: **Update `toml_edit` to 0.25.21** (after 12I1, 12I2). Finding R3:
  0.25.20 fixes a stack overflow on invalid TOML, which aborts the program and
  which the property tests cannot show. Set `toml_edit = "0.25.21"` and update
  `Cargo.lock`. Stored data is not affected.
  *Done when:* a unit test with the kind of input that overflowed before (from
  the upstream fix) passes for both `Configuration::parse` and
  `LockFile::parse`, and the minimum Rust version is still 1.85.

- [x] 12I6: **Safe files, paths and Git in `knapsac init`** (after 12I3).
  Findings R1, R2 and R10.
  `init` creates every new file with a `file_access` function that uses
  `OpenOptions::create_new`, so that a file that appears while the question is
  open is the error `Exists` and is not overwritten, and is not recorded for the
  undo. A directory is recorded only after `create_dir` succeeded. `.gitignore`
  is read again after the question, before it is changed. `.` and `..` are
  removed from `--path` as text first, as the
  [design](../../design/configuration-file.md#knapsac-init) says, so that the
  directory and the default name agree. `git_command` removes `GIT_DIR`,
  `GIT_WORK_TREE` and the other variables that point `git` at a repository in
  every build, as the [design](../../design/central-cache.md#talking-to-git)
  says. `--verbose` also shows the `git rev-parse --show-toplevel` that
  `file_access::repository_root` runs, as the design says for every call of
  `git`, so that function gets the `Output`.
  *Done when:* tests show that a `KnapSaC.toml`, a source file or a change to
  `.gitignore` made in the `Ask` callback is kept, and the undo removes nothing
  that `init` did not create; that `--path new/.` and `--path new/..` work with
  a missing `new`; that `git` started by KnapSaC does not see a `GIT_DIR`
  or `GIT_WORK_TREE` from the environment; and that `init --verbose` prints
  the `git rev-parse` line.

- [x] 12I7: **Fixes to reading both files** (after 12I1, 12I2, 12I5).
  Findings R4, R5, R6, R8 and R9.
  The lock file has exactly one project, and every name in `dependencies` has a
  `[[package]]`, as in the
  [design](../../design/versions-and-lock-file.md#checks-when-it-is-read).
  `[packages]` must not list the name of the root's own `[package]`
  ([design](../../design/configuration-file.md#packages)). The line lookup, the
  descriptions of values and the rules for `relative-path` and `absolute-path`
  that `configuration.rs` and `lock_file.rs` both have move to one place; the
  second import of `std::path::Path` in `main.rs` is removed.
  `[profile.exec]` gets its own reason: profiles follow the rules for package
  names. `LockFile::write` syncs the temporary file before the rename, through
  a `file_access` function.
  *Done when:* a test for each new error passes, the error for `[profile.exec]`
  names profiles, and all existing tests still pass after the code is moved.

- [x] **All checks** (*Procedures* in doc/dev/claude.md).
  The build with Rust 1.85, the minimum version, was skipped at the user's
  decision: the sandbox could not install the toolchain. See
  [automatic checks](../unplanned-work.md#automatic-checks).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
