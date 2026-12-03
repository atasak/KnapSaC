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
- **12I3, `--verbose`** shows `git init`, but not the
  `git rev-parse --show-toplevel` that `file_access::repository_root` runs to
  look for a working tree, because that function has no `Output`. The design
  says that `--verbose` shows every call of `git`. Recommend: give
  `repository_root` the `Output` in the step that next changes it, or now in a
  small step.
- **12I3, a broken `.git`:** a `.git` file that points nowhere, a bare
  repository or a `.git` directory as `--path` make `git rev-parse` fail with
  another error than "not a git repository", so `init` stops with that `git`
  error before it changes anything. That seems right, but the design does not
  say it.

## Review findings

Findings from the current design check or full review.

Phase 12's full review. All checks passed (8 of 8, 207 unit tests and the
program's tests). `cargo update --dry-run --verbose` offers `toml_edit`
0.25.21, `toml_parser` 1.1.7 and `hashbrown` 0.17.2; `proptest` 1.12 and
`wasip2` 1.0.4 need a newer Rust than 1.85.

### R1: `init` can overwrite a file that appears while it asks

**Data safety.** `Plan::check` (`src/init.rs`) checks that `KnapSaC.toml`
and `src/<file>.sac` do not exist, and reads `.gitignore`, before the question
for a directory that is not empty. `Plan::carry_out` then writes with
`file_access::write`, which is `fs::write` and truncates an existing file. The
question can stay open for any time, so a file that the user (or an editor)
creates or changes meanwhile is overwritten, and changes to `.gitignore` are
lost when the old contents plus `/target/` are written. The design says
"KnapSaC never overwrites or deletes a file that existed before". After such a
failure, `Undo` would also remove the file, since it was recorded before it
was written. The same holds for a directory: `Created::Dir` is recorded before
`create_dir`, so a failure because it already exists makes `Undo` remove that
directory if it is empty.

**Recommendation:** add a `file_access` function that creates a new file
(`OpenOptions::create_new`), and use it for every file that `init` creates; an
existing file is then the error `Exists`, and is not recorded in `Undo`.
Record a directory only after `create_dir` succeeded. Read `.gitignore` again
after the question, or compare it with what was read, before changing it. Add
tests that create the file in the `Ask` callback.

### R2: `--path new/.` and `--path new/..` fail when `new` does not exist

**Paths.** `init --path new/.` gives `dir = <cwd>/new/.`. `Plan::check` finds
it missing and plans `create_dir("<cwd>/new/.")`, which fails with "No such
file or directory", because `mkdir` does not create `new` for `new/.`
(checked with `mkdir <tmp>/new/.`). For `new/..`, `Path::parent` gives
`<cwd>/new`, so both `<cwd>/new` and `<cwd>/new/..` are planned; the second
fails with "File exists", `Undo` then warns that it cannot remove
`<cwd>/new/..`, and removes `new`. `default_name` already removes `.` and `..`
as text, so the name and the directory disagree about which directory is meant.
The existing test uses `matrix/sub/../.` with `sub` present.

**Recommendation:** in `init`, make `options.dir` from its `components()`
(which removes `.`) and remove `..` as text, as `default_name` does, before
`Plan::check`, so that the directory and the name agree. Add tests for
`new/.` and `new/..` with a missing `new`.

### R3: update `toml_edit` to 0.25.21 for a stack overflow on invalid TOML

**Dependencies.** `Cargo.toml` has `toml_edit = "0.25.15"`, locked at
0.25.15. Its changelog: 0.25.20 (2026-11-21) "handle a stack overflow on
invalid TOML files" (`toml_parser` 1.1.6), and 0.25.21 an error instead of a
stack overflow for many dotted keys in the `serde` path, which KnapSaC does
not use. A stack overflow aborts the process; it is not a panic, so the
property tests that reading any text never panics cannot show it. KnapSaC
reads `KnapSaC.toml` of downloaded packages and `KnapSaC.lock` from pull
requests, which are not trusted. 0.25.16 to 0.25.19 only make writing and
`serde` faster. The MSRV stays 1.85.

**Recommendation:** a step that sets `toml_edit = "0.25.21"`, updates
`Cargo.lock`, and adds a unit test with the kind of input that overflowed
(from the upstream fix) for `Configuration::parse` and `LockFile::parse`. It is
a patch update; stored data is unaffected.

### R4: the lock file may have no project, two projects, or unknown dependencies

**Design.** `Reader::package` (`src/lock_file.rs`) reads every entry without
`source`, `relative-path` and `absolute-path` as the project. So a file with
two such entries, or none, is read without an error, and so is
`dependencies = ["ghost"]` where `ghost` has no `[[package]]`. The design's
*Checks when it is read* does not mention these; *When the lock file changes*
(phase 14) only compares the lock file with the `KnapSaC.toml` files.

**Recommendation:** add to *Checks when it is read*: exactly one entry is the
project, and every name in `dependencies` is a `[[package]]` of the file; both
errors name the package and the field. Then a small implementation step.
Alternative: state in the design that the fit check of phase 14 covers this.

### R5: `[packages]` may list the name of the root's own `[package]`

**Design.** A root `KnapSaC.toml` with `[package] name = "numerics"` and
`[packages] numerics = "libs/numerics"` is accepted. The design's lookup takes
the root first, so the entry is silently unused, although whoever wrote it
probably meant the other directory.

**Recommendation:** make this an error in the design (`[packages]`) and in
`Reader::packages`, with a test.

### R6: code that `configuration.rs` and `lock_file.rs` both have

**Code quality.** `Reader::line` is the same in both files; `Node::description`
and `describe`/`describe_value` give the same texts; the rules for
`relative-path` and `absolute-path` are written twice
(`configuration.rs`, `Reader::dependency`, and `lock_file.rs`, `Reader::path`),
although the design says the lock file follows the rules of `[dependencies]`.
Both files are about 900 lines. Smaller: `main.rs` imports `std::path::Path` a
second time inside the `real-directories` block.

**Recommendation:** move `line` and the description of a value into one
private module, and give `configuration.rs` one function for the path rules
of a dependency that `lock_file.rs` calls. Remove the second import.

### R7: two pages still say that `add` is unplanned

**Documentation.** `doc/dev/conventions.md` (*The crate*, the `toml_edit`
point) says that `add` and `remove` need `toml_edit`'s layout "(see
[unplanned work](unplanned-work.md#later-features))", and
`doc/design/command-line-interface.md` says "Commands that may follow later,
such as `add`, are in unplanned work". Commit 9c25073 moved them to
[phase 18](plan/phase-18.md).

**Recommendation:** point both to the plan's phase 18 instead.

### R8: a profile called `exec` gets the reason for packages

**Command-line interface.** `ProfileName::new` calls `PackageName::new`, so
`[profile.exec]` gives "`exec` is not a package name, because `knapsac debug
exec/<name>` means an executable of the project", which is not why a profile
may not have it.

**Recommendation:** a message of its own, such as "`exec` is not a profile
name, because profiles follow the rules for package names". Or decide that a
profile may be called `exec`, and change the design.

### R9: the lock file is renamed without being synced

**Data safety.** `LockFile::write` writes `.KnapSaC.lock.tmp` with `fs::write`
and renames it, without `sync_all`. After a power failure, some file systems
can leave an empty or partial `KnapSaC.lock` after the rename, which the design
rules out ("Writing never leaves a partly written file"). An interrupted
process is handled correctly.

**Recommendation:** sync the temporary file before the rename, through a
`file_access` function; syncing the directory as well is optional. Or say in
the design that the rule covers an interrupted process only.

### R10: in real use, `git` in `init` follows `GIT_DIR` from the environment

**Git.** `file_access::git_command` removes `GIT_DIR`, `GIT_WORK_TREE` and
the other repository variables only without `real-directories`. In real use,
`knapsac init` run with `GIT_DIR` set (for example from a Git hook or a
shell that exports it) makes `git rev-parse --show-toplevel` and `git init`
use that repository: `init` may decide that it is inside a working tree, or
`git init` reinitializes the other repository instead of making
`<dir>/.git`. The design does not mention these variables.

**Recommendation:** remove these variables in every build, since KnapSaC
always names the repository itself, and say so in the design
(`file-access.md` or the central cache's Git section). Code from phase 11; the
first command that is affected is `init`.
