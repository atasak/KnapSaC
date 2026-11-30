# Designing a step

Used when the user asks for the next design step. In Claude Code: `/design`.

## Find the step

- Run `node .claude/helpers/current-step.cjs --design`. It prints the first open
  design step in the plan, or the first open *Design steps* item with its
  points. If it cannot find one because of an error, look in the phase files, in
  the order of `doc/SUMMARY.md`.
- If the user names a step or phase, use that one instead.
- Read the steps it builds on and the design pages it affects, including
  **Gaps and contradictions**. Check the thesis where the reasoning matters.

## Do the step

- **Change only documents.** Work in code, tests or dependencies becomes an
  implementation step that waits for the design check. This includes bug fixes.
- **Discuss the decisions with the user**, at most 5 at a time, each with a
  recommendation.
- **Update the design pages** as described under *Documentation* in the
  [work instructions](../claude.md#documentation). Revise the implementation
  steps to match.
- **For a *Design steps* item**, turn its points into design steps. Every point
  must become a step, be dropped by the user, or move to
  [unplanned work](../unplanned-work.md).

## Finish

The step is done when the documents describe its topic and the user approves
them. Then [finish the step](finish-step.md) and name the next design step. If
there are none left in the phase, the [design check](design-check.md) is next.
If an earlier phase is not wrapped up, say that the check must wait for it.
