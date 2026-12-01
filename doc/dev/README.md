# Development

This section describes the state of the KnapSaC code, the work that remains and
how we work.

| Page | Contents |
|---|---|
| [What is implemented](implemented.md) | Features and commands, with evidence and test coverage |
| [Known problems](problems.md) | Defects, differences from the design, and uncertain concerns |
| [The refactor branch](roadmap.md) | Why KnapSaC starts over, and does not use `module_deps_refactor_2` |
| [Implementation plan](plan/index.md) | All planned work, in phases and steps |
| [Finished phases](done/index.md) | Phases that are complete |
| [To review](to_review.md) | Steps and findings for the user to review |
| [Unplanned work](unplanned-work.md) | Ideas and work for later |
| [Work instructions](claude.md) | How we work, and the procedures |
| [Code conventions](conventions.md) | How new and changed code is written |

## Main conclusions

1. **The code is an early prototype of a different design.** It registers Git
   repositories as packages and lists modules and dependency URLs in a
   `manifest.json` per package. It has no standalone modules, stray modules,
   executables, output locations, package versions or builds. See
   [the comparison with the design](problems.md#differences-from-the-design).
2. **A compiler cannot use it as designed.** The commands that `sac2c` needs do
   not exist. Of the designed command names, the program has only `add`,
   `remove` and `search`, and these work differently.
3. **`add` can destroy data.** It always replaces `manifest.json` with an empty
   manifest. This happens even if the file belongs to something else. `download`
   uses the same code. Do not use the program on real packages. The code will be
   removed, not fixed. See
   [problem 1](problems.md#1-add-and-download-overwrite-manifestjson).
4. **The tests are safe to run, but important cases are missing.** Each test
   that uses files has its own temporary directory, and no test uses the network.
   Unusual Git settings are an
   [accepted risk](conventions.md#tests). The program itself has no tests. See
   [Test coverage](implemented.md#test-coverage).
5. **`module_deps_refactor_2` is closer to the design in the thesis, but
   unfinished.** Its library compiles, but the current program does not compile
   with it. It has no tests, no `download` and no code that writes a manifest. Its
   upload code can push to the wrong remote.
6. **KnapSaC starts over.** The design has changed so much that little of the
   current code or the branch can be used. KnapSaC is not in use, so nothing has
   to stay compatible. See [the decision](roadmap.md#decision).

## What was audited

- **Commit:** `10b3abd` on branch `merge-knapsac-lib`. Its parent, `202023c`,
  moved the program to `src/tool/` and the library to `src/lib/`. It also made
  the root `Cargo.toml` a virtual workspace. The packages are still called
  `knapsac` and `knapsac_lib`.
- **Changes during and after the audit:** the code was first read at `f569272`,
  before `202023c`. In the Rust files, `202023c` changed only documentation
  comments: some names were replaced by mistake. Commit `b8b4291` restored them
  after the audit. At `b8b4291`, all Rust files are **identical to `f569272`**,
  apart from their location.
- **The imported library** at `b8b4291` has the same source files and
  `Cargo.toml` as commit `0ccb3ca` from its original repository.
- **Branches:** `knapsac-lib/module_deps_refactor` (`834b28d`) and
  `knapsac-lib/module_deps_refactor_2` (`a0079d1`). The first is an ancestor of
  the second, so the second contains all of its commits.
- **Not audited:** `sac2c`, which is not in this repository, and dependencies
  from crates.io. No security audit of the dependencies was done.

## Method and checks

All source code and tests were read. Each command was traced from
`src/tool/src/options.rs` through `src/tool/src/main.rs` to the library. All
source files on both branches were read too.

On these pages:

- **Reproduced** means that the problem was seen when running the program or the
  compiler.
- **Found by reading** means that it follows from the code but was not run.

| Check | Code | Result |
|---|---|---|
| `cargo check --all-targets` for the whole workspace | `10b3abd` and `b8b4291` | Passed without warnings. This does not compile documentation examples. |
| `cargo build --workspace` | `10b3abd` | Passed, using a separate target directory |
| Commands, using a temporary registry and package | **Before `202023c`** | Ran all commands except `download`. Results are under [What is implemented](implemented.md#tested-commands). |
| `cargo check` of the `module_deps_refactor` library | `834b28d` | Passed with 2 warnings about unused code |
| `cargo check` of the `module_deps_refactor_2` library | `a0079d1` | Passed without warnings |
| `cargo check` of the current program with that library | Program from `10b3abd`, library from `a0079d1` | **Failed with 23 errors** |
| `cargo test` | – | **Not run during the audit.** Newer results are under [Test coverage](implemented.md#test-coverage). |
| `download` | – | **Not run**, because it needs a remote repository |
| `module_deps_refactor_2` at run time | – | **Not run**, because it always uses a registry in the home directory, and some operations commit or push |

**The commands were not run again after the move.** They were run with a binary
built while the files were being moved. Its library files matched `f569272`, and
its program files matched a copy made before the move. In these pages,
"reproduced" results for commands come from that binary. They are expected to
apply to `b8b4291`, because its Rust files are identical to those in `f569272`.

The branches were compiled from copies outside the project, with newly resolved
dependency versions.

The test package was a minimal Git repository, written by hand and without any
commits. Registry and package paths were always absolute and pointed to
temporary files.

**Why the tests were not run during the audit:** running them normally was
unsafe at the time, because of
[problem 2](problems.md#2-the-tests-affect-files-outside-the-project). An attempt
to run only the unit tests, with a separate temporary directory, was blocked by
the audit environment.

A combined run was also blocked. It would have tested a module path containing
`..`, and `search` with a missing manifest. Those two problems were found by
reading. A later call, already queued when the run was blocked, repeated its
`add` command. That call tested an SSH-style remote and `initialize` on a
registry with a package. **Its results are not used as evidence**; both
behaviours are described from reading the code. The other experiments were not
repeated after the move, because they use commands that were part of the blocked
run.

## The thesis compared with the code

The thesis (June 2023) describes an implementation that differs from the code
here. This table checks its claims **against this repository only**. The user
asked whether there is newer code for KnapSaC or `sac2c`, and there is none.

"Branch" means `module_deps_refactor_2`. **The branch contains only the library
and no command-line program.** It can therefore support a claim about an
operation, but not about a command. "Partly" means that only part of the claimed
operation exists. [Known problems](problems.md#problems-in-module_deps_refactor_2)
lists the branch's defects.

| Claim in the thesis | Current code | Branch |
|---|---|---|
| `package create` (§10.4) | No | Partly: `Registry::package` |
| Package versions (§10.4) | No | Partly: `Registry::publish` commits and tags, but writes no manifest |
| `package upload` (§10.4) | No | Partly: `Registry::upload`; no forced push |
| `package download` (§10.4) | Partly: `download` clones the default branch, but takes no version and builds nothing | No |
| `upload` does not update the identifier correctly (footnote 44) | No such operation | Yes: it never changes the identifier |
| `mark-as-module` can rename a module without updating dependencies on it (footnote 40, §13.3.1) | No such operation | Yes: `Registry::mark_as_module` |
| `remove` supports executables and standalone modules, and removes dependencies on them (§13.3.2) | No: it removes packages | Partly: modules only. Executables cannot be removed. |
| `remove` does not support packages or package modules (footnote 41, §13.3.2) | Different: packages are all it removes | Partly: `Registry::remove_package` removes packages. There is no operation for a single package module. |
| Dependencies can be removed, but not with a command (§10.4) | Different: `remove-dependency` removes a package URL | Yes: used internally when removing modules and packages |
| `search` finds only installed packages (§13.2) | Yes, but it lists packages instead of modules | Yes: it searches only the registry |
| `add package-module` is not implemented (B.15), and package dependencies are untested (§13.3.3) | No such dependencies | Consistent: library code exists, but without versions, a command or tests |
| A stray dependency stores its identifier twice (footnote 45) | No such dependencies | Yes: it is both the map key and part of `Dependency::Stray` |
| `sac2c` changes I–IV are implemented (§10.4) | **Cannot be checked: `sac2c` is not in this repository** | Cannot be checked |
| Change V, linking by absolute path, is not implemented (§10.4, §13.1) | Cannot be checked | Cannot be checked |

**No code here supports all of the claims in §10.4.** In particular, neither
version can download a specific version of a package and build it, and the
program has none of the package commands. The branch has several of the
limitations described in the thesis, so its design appears closer to that
implementation. It is still missing operations that the thesis says exist.

### Lines of code

| | Thesis (ch. 12) | Current code | Branch |
|---|---|---|---|
| Library | 916 | 917 | About 800 |
| Program | 1122 | 462 | None |

The thesis does not say how it counted lines. The current figures include blank
lines, comments and tests, but not the test support crate in
`src/test_support`. Much of the library consists of documentation examples. The
branch figure was calculated from Git's change statistics, not counted.

**The similar library sizes do not show that this is the same code.** Its
features are different. The program is also less than half the size given in
the thesis.
