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
