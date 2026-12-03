# The design check

This checks a phase's design before it is built, while mistakes are still easy
to fix. In Claude Code: `/design-check`.

It runs when the phase's design steps are done **and** every earlier phase is
wrapped up. Otherwise, say which phase it is waiting for.

## Read

Use one fresh subagent, so that the design discussion does not influence the
check. This procedure is the user's request to start it. Tell it the phase,
which design pages changed, and what to look for. It only reads and reports; it
does not change files.

It compares the changed pages with each other, the rest of the design, the
existing code and the phase's implementation steps. It looks for:

- mistakes, contradictions and unclear terms;
- open gaps that an implementation step depends on;
- unexplained differences from the thesis;
- missing checks on data from files, users or other programs;
- operations that could lose data, affect the wrong repository, or leave work
  half-finished after an error;
- problems when several compilers use KnapSaC at once;
- a design that is too complex or too limited;
- implementation steps that are missing, in the wrong order, or do not match the
  design.

## Handle the findings

1. Check the findings. Write them under *Review findings* in
   [To review](../to_review.md), numbered R1, R2 and so on. Give the exact
   situation and a recommendation for each.
2. Add the user's items from *Manual code review* in
   [unplanned work](../unplanned-work.md#manual-code-review).
3. Discuss them with the user, at most 5 at a time.
4. When all are decided, plan them, in as few steps as makes sense (see
   [Steps and phases](../claude.md#steps-and-phases)):
   - Design changes become design steps before the check. Repeat the check for
     those steps when they are done.
   - Code changes become new or revised implementation steps.
   - Work for later goes in [unplanned work](../unplanned-work.md).
5. Remove the decided items, including rejected ones, from *Review findings* and
   *Manual code review*.
6. If no design changes are left, tick *Design check* and add a line about what
   was found and decided.
7. Commit as described in [finishing a step](finish-step.md#the-commit), with
   the message `Phase n: design check`. Clean up `target/claude/design/`, with
   the rules for files in the [wrap-up](wrap-up.md). Ask the user to push.

A design step added after the check is checked in the
[full review](full-review.md).
