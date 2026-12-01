# Unplanned work

Ideas and work that are not in the [implementation plan](plan/index.md) yet.
Delete an item when it is planned or decided.

## Manual code review

The user's own review points. Each design check and full review discusses them
together with its findings.

## Workflow

These parts of the workflow that we adapted may be useful later:

- **Running a phase unattended.** Each step would run in a fresh subagent, and
  steps that need a decision would wait. Consider this only after step 2I1 is
  done and one phase has been completed step by step. It also needs a procedure
  for reviewing the finished steps together.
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
    - Make it a separate package in `dev/`, outside KnapSaC's workspace, so that
      its dependencies stay out of KnapSaC. Add its formatting and Clippy checks
      to `all_checks.py`, and change the link check's command there and in the
      procedures.
    - Keep small example projects with their expected results in the repository.
      They cover every rule, and things that must not be reported. A Python test
      runs the built program on them, so this does not need `cargo test`.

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
- **Checks:** `cargo build --workspace --locked` and
  `cargo test --workspace --locked` on both platforms. Links, the session start
  hook's tests and the book only on Linux, with a fixed version of `mdbook`. Add
  formatting, Clippy and API documentation once 3I4 is done.
- **When:** every push to a branch, pull requests from forks, and manual starts.
  A newer push cancels the older run on the same branch, except on `main`.
- **Rust:** the latest stable version, updated and printed in each run.

## For the design of phase 3

- **Restrict file access by default.** The user has agreed to plan a design step
  and an implementation step for this in phase 3. The proposal for the design:
    - Without the Cargo feature `real-directories`, KnapSaC only uses paths in one
      new temporary directory, which is given explicitly. The feature is off by
      default, also in release builds. KnapSaC refuses other paths and never
      redirects them. If no directory is given, it stops.
    - Compilation fails if the feature is combined with `test`, `doctest` or
      `debug_assertions`. This does not cover integration tests in release mode,
      so test commands never enable the feature.
    - The caller gives the directory to the library, without global state. Before
      each operation, the library checks the resolved paths, including `..`,
      symbolic links and the parents of new files. It also checks the repository
      root that Git finds, and that remotes are local and in the directory.
    - Decide how this works for compilers that KnapSaC starts. Coordinate the
      design with 3D5, 3D6 and 3D8. Implement it after 2I1, but before 2I2 and any
      other step that changes how KnapSaC writes files. Decide the order with 3I4
      and 3I5.
- **Should loading a registry check the file extension?** `Registry::save` only
  accepts `.json`, but `Registry::load` accepts any extension. A registry in a
  `.txt` file can therefore be loaded, but not saved. Decide this in 3D6.

## Optional features

These are ideas from the thesis. They are **not** needed to complete the plan.
The [full list](../design/limitations-and-future-work.md#future-work) gives more
detail:

- Offer packages from online sources in search results, and install the chosen
  package (§13.2).
- Support packages and package modules in `remove` (§13.3.2). First decide what
  should happen to modules that depend on them. The concept allows this, but
  there is
  [no command for it](../design/command-line-interface.md#operations-without-a-command).
- Try KnapSaC with other compilers, or as a system package manager (§13.4).
- Study other package managers (§13.5) and work on a common standard (§13.6).
- Check versioning rules automatically (§11.0.1, ch. 12), or use constraint
  solvers (§11.1.2).
- Tell developers about new versions (§6.5.3). The thesis suggests this but does
  not design it or list it as future work.

The thesis also lists three improvements that are **already planned**: linking
by absolute path (§13.1, step 6I4), correct renaming (§13.3.1, step 4I1), and
completing and testing package dependencies (§13.3.3, steps 5I4 and 5I8).
