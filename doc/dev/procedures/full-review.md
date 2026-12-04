# The full review

This reviews a phase's design, code and documentation together, after its
implementation steps are done. In Claude Code: `/full-review`.

## Read

- **Use one fresh subagent.** This procedure is the user's request to start it.
  Tell it the phase file, the phase's commits, and what to look for. It reads
  what the phase changed and what that affects. It only reads and reports; it
  does not change files.
- **Run [all checks](all-checks.md).** Each failure is a finding.
- **Check for dependency updates** with `cargo update --dry-run --verbose`. This
  does not change `Cargo.lock`. Read the release notes before recommending an
  update to a direct dependency, or to one that handles Git, files or stored
  data. This is not a security audit. Do not update anything during the review.

## What to look for

- **Design:** mistakes, unclear terms, differences between the code and the
  design, unexplained differences from the thesis, and design steps that were not
  covered by the design check
- **Data safety:** lost or overwritten data, partial changes after errors,
  problems with simultaneous use, and missing checks on data from files, users or
  other programs
- **Git and other programs:** the wrong repository or remote, unrelated changes
  in a commit, changed history, and ignored failures
- **Paths:** relative paths, `..`, symbolic links, and paths outside a package
- **Command-line interface:** incorrect output, exit codes or help
- **Errors:** panics for expected errors, and lost causes
- **Tests:** missing tests, tests that can pass for the wrong reason, and tests
  that affect files outside their own temporary directory or use the network
- **Code quality:** unnecessary complexity, inefficiency, duplicate or unused
  code, code in the wrong place, files that are too large (except test files),
  and differences from the [conventions](../conventions.md)
- **Documentation and plan:** outdated text, also in the
  [user guide](../docs.md#the-user-guide) and `README.md`, and steps that are
  missing or in the wrong order
- Anything else worth discussing

## Handle the findings

1. Check the findings. Write them under *Review findings* in
   [To review](../to_review.md), numbered R1, R2 and so on. Give the exact
   situation and a recommendation for each.
2. Add the user's items from *Manual code review* in
   [unplanned work](../unplanned-work.md#manual-code-review).
3. Discuss them with the user, at most 5 at a time.
4. When all are decided, plan them in one go, in as few steps as makes sense
   (see [Steps and phases](../claude.md#steps-and-phases)):
   - Work for this phase becomes steps between *Full review* and *All checks*.
     Each step names its findings. Anything that needs design first becomes a
     design step.
   - Each major dependency update gets its own step. If it affects stored data,
     the step also checks that data from the old version still loads.
   - Work for later goes in [unplanned work](../unplanned-work.md).
5. Remove the decided items, including rejected ones, from *Review findings* and
   *Manual code review*.
6. Tick *Full review*. Commit as described in
   [finishing a step](finish-step.md#the-commit), with the message
   `Phase n: full review`.
