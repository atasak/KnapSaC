# Unplanned work

Ideas and work that are not in the [implementation plan](plan/index.md) yet.
Delete an item when it is planned or decided.

## Manual code review

The user's own review points. Each design check and full review discusses them
together with its findings.

## Workflow

These parts of the workflow that we adapted may be useful later:

- **Parallel sessions**, such as designing one phase while implementing another.
- **Hooks that record each session's files and check them at the end of a turn.**
  These are most useful with subagents or parallel sessions. A missing link
  check script must be reported as an error. From reading the original hook, it
  would silently skip the check.

This improvement is agreed, but not planned yet:

- **Rewrite the link check in Rust, with a Markdown parser library.**
  `dev/scripts/check_links.py` now contains its own partial Markdown parser,
  which is hard to maintain and has no permanent tests. Use `pulldown-cmark`, and
  first check that the installed mdBook uses it too, and with which version and
  options.
    - Keep the current rules, which are described at the start of the script. The
      user has agreed to them. Keep using the script until the new program gives
      the expected results.
    - Make it a separate package in `dev/`, so that its dependencies stay out of
      KnapSaC. Add its formatting and Clippy checks
      to `all_checks.py`, and change the link check's command there and in the
      procedures.
    - Keep small example projects with their expected results in the repository.
      They cover every rule, and things that must not be reported. A Python test
      runs the built program on them, so this does not need `cargo test`.
      `cargo test` is now allowed, so ask the user whether this should still be a
      Python test.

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
- **Minimum Rust version:** `Cargo.toml` says `rust-version = "1.85"`, but no
  check builds with 1.85, and Cargo's resolver keeps dependencies at versions
  that support it (`proptest` 1.12 needs 1.88). Add a build with that version,
  or decide on another minimum.
- **When:** every push to a branch, pull requests from forks, and manual starts.
  A newer push cancels the older run on the same branch, except on `main`.
- **Rust:** the latest stable version, updated and printed in each run.

## Before the first release

Until the first release, the formats of the cache, `KnapSaC.toml` and
`KnapSaC.lock` can change without converting older files. Before that release,
decide how later versions handle older formats, so that lock files keep working.
Plan a step for what this needs. KnapSaC is not released until it is ready.

## Later features

These come after the first version. Decide with the user which of them become
phases, and in what order:

- **Changes to `sac2c`**, such as
  [linking by absolute path](../design/sac-compiler-integration.md#later-change-link-by-absolute-path),
  so that the linker cannot choose a library with the same name from another
  directory.
- **An update check**, which reminds the user of newer versions, or runs from
  time to time. It never changes the lock file without the developer's consent.
- **An index from modules to packages**, so that KnapSaC can suggest a package
  for a module that cannot be found.
- **Options for `sac2c` for a single package**, instead of for the whole
  build (see [building](../design/building-and-running.md#options-for-sac2c)).
- **Workspaces** of several packages that are built together, as in Cargo.
  Until then, packages that are developed together use path dependencies.
- **A command that bundles an executable** with all the dynamically linked
  libraries that it uses, so that it can be distributed easily. Programs now
  find their module libraries in the cache through the `rpath`. Like
  `knapsac build` and `knapsac run`, it must download and build whatever is
  missing from the [cache](../design/central-cache.md#everything-that-is-missing-is-made-again).
- **More commands**, as in Cargo: `add` and `remove` to change the
  dependencies in `KnapSaC.toml`, `tree` to show the dependencies, `fetch` to
  download them without building, `test`, `search` in the package index, and
  `--offline`. The first version has the commands on the
  [command-line page](../design/command-line-interface.md#commands).
  The user wants `add` and `remove` (perhaps as `knapsac package add` and
  `knapsac package remove`). They must keep the comments and layout of
  `KnapSaC.toml`, which is why KnapSaC reads it with `toml_edit`. They need a
  design change first: the
  [lock file page](../design/versions-and-lock-file.md) says that KnapSaC never
  changes `KnapSaC.toml`, and the
  [rationale](../design/rationale.md#separate-configuration-and-lock-files) says
  that people write it.
- **Submodules and Git LFS** in packages. The
  [cache](../design/central-cache.md#downloading-a-version) downloads neither.

Aliases are not possible without large changes to `sac2c`, because it knows
modules only by their name (see [phase 10](done/phase-10.md)).

## Optional features

These are ideas from the thesis. They are **not** needed to complete the plan:

- Check versioning rules automatically (§11.0.1, ch. 12).
- Study other package managers (§13.5).
