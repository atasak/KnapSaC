# Unplanned work

Ideas and work that are not in the [implementation plan](plan/index.md) yet.
Delete an item when it is planned or decided.

## Manual code review

The user's own review points. Each design check and full review discusses them
together with its findings.

## Workflow

These parts of the workflow that we adapted may be useful later:

- **Hooks that record each session's files and check them at the end of a turn.**
  These are most useful with subagents or parallel sessions. A missing link
  check script must be reported as an error. From reading the original hook, it
  would silently skip the check.

## Automatic checks

This was step 2I3. Run builds and tests automatically on every supported
platform. The user postponed this until the project is more mature and has moved
to its group. It can then probably use the group's runners. Until then, the
[procedures](claude.md#procedures) run the checks, but only on the computer where
they are used. Nothing has been set up yet.

Decide which service to use after the move, and check that it has runners for
both platforms. If a platform needs changes to KnapSaC's code, plan them
separately, and ask the user whether to wait with that platform. The user has
already decided:

- **Platforms:** Linux x86-64 and macOS on Apple Silicon. Not Windows, because
  SaC does not support it. Windows users can use WSL.
- **Checks:** `cargo build --locked` and `cargo test --locked` on both
  platforms. Links, the session start
  hook's tests and the book only on Linux, with a fixed version of `mdbook`.
  Also formatting, Clippy and API documentation.
- **When:** every push to a branch, pull requests from forks, and manual starts.
  A newer push cancels the older run on the same branch, except on `main`.
- **Rust:** the latest stable version, updated and printed in each run.

Not decided yet: also building with the minimum version in `Cargo.toml`'s
`rust-version` (1.100). All checks build and test with it, or with a stable
version that matches it; the question is whether CI does too.

## Before the first release

Until the first release, the formats of the cache, `KnapSaC.toml` and
`KnapSaC.lock` can change without converting older files. Before that release,
decide how later versions handle older formats, so that lock files keep working.
Plan a step for what this needs. KnapSaC is not released until it is ready.

## The user guide

- **Putting the book online,** for example on GitHub Pages or sac-home.org, so
  that users can read the [user guide](docs.md#the-user-guide) without
  building the book. Where it is hosted is decided outside this repository.
- **A test of the guide's examples,** for example one that reads every
  `KnapSaC.toml` example in `doc/guide/` with KnapSaC's own parser. The
  examples are checked by hand for now.
- **Build scripts must not change their package's files.** The guide's page
  on build scripts says that this is strongly discouraged: a script writes
  only into `KNAPSAC_OUT_DIR`. KnapSaC's check after a script in `target/` is
  not complete (a file that the script creates only if it is missing, a file
  rewritten with the same contents, SaC files and `KnapSaC.toml`), and a
  script that does this anyway is the package author's fault.

## Later features

These come after the first version. Decide with the user which of them become
phases, and in what order:

- **Changes to `sac2c`**, such as
  [linking by absolute path](../design/sac-compiler-integration.md#later-change-link-by-absolute-path),
  so that the linker cannot choose a library with the same name from another
  directory.
- **Whitespace in the include directories of C files.** The
  [C files](../design/building-and-running.md#c-files) of a package in the
  cache get `-Xp -I<dir>` with a directory in its source entry, whose path
  holds the package's directory from
  [`[packages]`](../design/configuration-file.md#packages). As far as known,
  nothing checks that directory for whitespace and the characters that the
  [cache's location](../design/central-cache.md#location) forbids, as
  `cpp-include` is checked. Not confirmed yet: first find out whether
  `sac2c` passes `-Xp` to the shell without quotes, then check the directory
  when the root's `KnapSaC.toml` is read, or the whole path before the build.
- **An update check**, which reminds the user of newer versions, or runs from
  time to time. It never changes the lock file without the developer's consent.
- **Editor integration for `KnapSaC.toml`**, such as a language server or a
  watch mode, which shows dependency problems while the file is edited. It
  would reuse the checks that [phase 21](plan/phase-21.md) moves before
  building. A cheap first part is a JSON Schema for `KnapSaC.toml`, which
  TOML language servers such as Taplo and Tombi use for completion, hover
  text and errors, found through SchemaStore or a `#:schema` comment. It
  would be written by hand from the
  [configuration file](../design/configuration-file.md), since the manifest
  is read without serde, and it covers only field names and types, not
  the checks that compare fields. A test could validate the example
  manifests of the tests against it, so that it stays in step with the
  design.
- **Expected results in IntegrationTests**, for example a line with the
  expected value next to `SEQ`, `CHECK` and `MT` at the start of each
  program, which upstream would add. The test of
  [phase 22](plan/phase-22.md) now checks only exit codes, because the
  output contains times and the results of `mt_pth` can differ in their last
  digits.
- **An index from modules to packages**, so that KnapSaC can suggest a package
  for a module that cannot be found.
- **Options for `sac2c` for a single package**, instead of for the whole
  build (see [building](../design/building-and-running.md#options-for-sac2c)).
  A package can now give its own SaC files only macros, through its features,
  and `-cppI`, through `cpp-include`. One form is Cargo's
  `[profile.<name>.package.<package>]`: the project gives options to the
  modules of one dependency. The standard library's CMake build uses
  `-maxoptcyc 2 -linksetsize 500` to build faster; as a package it builds
  without them, more slowly (see
  [phase 22](plan/phase-22.md), *Targets and options*).
- **Warnings of the standard library with clang.** `sac2c` compiles the
  generated C and the C files with `-Werror`. The standard library's CMake
  build adds `-Xc -Wno-…` flags, checked against the C compiler, to the
  generated C of its modules (`c2x-compat`, `gnu-line-marker`,
  `stringop-overflow`, `comma`, `unreachable-code`) and to its Flex and Bison
  objects. Its package uses none, because with GCC everything compiles
  without them, and it cannot give options to its own modules. With clang,
  as on macOS, this is not tested. Workaround: the project's profile adds
  the `-Xc -Wno-…` flags; the build script can add its own for the Flex and
  Bison objects. Warnings in generated code are best switched off in
  `sac2c`'s own `RCCCFLAGS`.
- **More of Cargo's [features](../design/configuration-file.md#features):**
  features that turn on other features, or features of a dependency, such as
  `ext = ["fulltypes", "stdlib/fulltypes"]`; optional dependencies, which a
  feature turns on; `--features <package>/<feature>` to choose a dependency's
  features on the command line; `--all-features`; macros with a value; and
  the features in the environment of a build script, as Cargo's
  `CARGO_FEATURE_<NAME>`, with the macros of the features in the key of a
  script entry. The C files of a package do not get the macros either; a C
  file that needs one now gets it from a build script. Until then, a package
  turns on related macros by listing all of them in one feature.
- **Workspaces** of several packages that are built together, as in Cargo.
  Until then, packages that are developed together use path dependencies.
- **A command that bundles an executable** with all the dynamically linked
  libraries that it uses, so that it can be distributed easily. Programs now
  find their module libraries in the cache through the `rpath`. Like
  `knapsac build` and `knapsac run`, it must download and build whatever is
  missing from the [cache](../design/central-cache.md#everything-that-is-missing-is-made-again).
- **`knapsac test`**, as in Cargo. It needs a design of what a test is in a
  SaC project. The commands `add`, `remove`, `tree`, `fetch` and `search`, and
  `--offline`, are planned in [phase 18](plan/phase-18.md) and
  [phase 19](plan/phase-19.md).
- **Generated SaC code**, such as a SaC file or a header that SaC code
  includes, made by a step before `sac2c -M`. A
  [build script](../design/building-and-running.md#limits) runs after `-M`,
  so it cannot make them.
- **`-Xp -iquote<dir>` for the include directories** of the targets that do
  not use `nvcc`, so that a package's `time.h` does not hide the system's
  `<time.h>` (see
  [not chosen](../design/building-and-running.md#not-chosen)). First check
  with `nvcc` whether it accepts `-iquote` for target `cuda`; the user checks
  this when they have it.
- **Submodules and Git LFS** in packages. The
  [cache](../design/central-cache.md#downloading-a-version) downloads neither.
- **Parallel Git work while choosing versions.** `pubgrub` asks for the
  versions of one package at a time, so the tags and manifests of a large tree
  are fetched one after the other. KnapSaC could fetch ahead of it by running
  several `git` processes at once, in threads. The
  [HTTPS client](conventions.md#the-crate) is not involved, because Git
  downloads through its own program.
- **A lock held for a moment after it is closed, if KnapSaC gets threads**,
  such as for parallel builds. A child process that one thread starts (`git`,
  `sac2c`) holds a copy of every open file until it runs its program, also of
  a lock file that another thread has just closed. A process that then wants
  the exclusive lock on `cache.lock`, or an entry's lock, waits for that moment
  and prints `Waiting for another KnapSaC process …`. It only delays. The tests
  of `knapsac cache clean` already meet it, since tests run in parallel, and
  ignore that line.

Aliases are not possible without large changes to `sac2c`, because it knows
modules only by their name (see [phase 10](done/phase-10.md)).

## Optional features

These are ideas from the thesis. They are **not** needed to complete the plan:

- Check versioning rules automatically (§11.0.1, ch. 12).
- Study other package managers (§13.5).
