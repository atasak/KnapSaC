# Reviewing the handed-over steps

This walks the user through what finished steps did, when the user asks for it.
In Claude Code: `/review`. It works from *Steps* in [To review](../to_review.md),
where the steps of a [phase run](implement.md), or steps that the user asked for
together, describe what they did and the small decisions they made (see
[finishing a step](finish-step.md#the-tick)). The findings under *Review
findings* are discussed by the [design check](design-check.md) and the
[full review](full-review.md) instead.

## Read

- **[To review](../to_review.md) is the source.** The review runs in the session
  that the user talks to, without a subagent, and does not review the code again.
- **Read the phase file** for each entry's step, to see whether a later step or
  a review finding (R*n*) already handles a point. The user is not asked to
  decide it twice.
- **Open the code or a commit** only to answer the user's question, or to check a
  claim that a recommendation depends on.
- **Take your own recommendation first** for every point in the groups of
  [What needs the user](finish-step.md#what-needs-the-user) that the user does
  not decide, and for every point that a later step or finding already handled.
  Remove them before the walk, and tell the user in one line per entry what
  was removed. Only the remaining points are walked through.

## Walk through the steps

Take the entries in order, at most 5 points at a time (see
[Discussing things](../claude.md#discussing-things)). Describe each step in one
or two sentences, in terms of what a user of KnapSaC or a developer now sees.
Then give its points:

- **To check:** what only the user can judge, and how to check it, such as a
  command to run with `KNAPSAC_TEST_DIR` (see [Tests](../claude.md#tests)).
- **Decisions to review:** what the step decided, why, and a recommendation to
  keep or change it. Name changed or removed tests that now check less.
- **Left undone:** a part of the *Done when* that is not met, and a check that
  did not run, with whether the given reason holds.
- **Already planned:** a point that a later step handles. Name that step. It
  needs no decision.

Say a step with no points left to decide in one line.

## After the decisions

- **Kept:** nothing changes.
- **To change:** add a new step to the phase, or untick the reviewed step (see
  [Steps and phases](../claude.md#steps-and-phases)). This session does not
  change code.
- **For later:** add it to [unplanned work](../unplanned-work.md).
- **Remove the entry** from *Steps* once all its points are decided, so that a
  stopped review can go on where it ended.
- **A phase run may add entries meanwhile.** Read
  [To review](../to_review.md) again right before removing entries. Remove only
  the entries that were walked through.
- **Commit** as described in [finishing a step](finish-step.md#the-commit), with
  a message such as `Review: 11I3 to 11I6`. If [To review](../to_review.md) also
  holds an uncommitted entry from a running phase, leave the file out of the
  commit. It goes in with that file's next commit.
