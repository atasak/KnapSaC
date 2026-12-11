# Workflow updates

Changes to the workflow, written so that an agent in another project with the
same workflow can apply them. Each update says what changed, why, and where.
The newest comes first.

## Review points that the AI decides itself

**Why:** the review list grew long with points that needed no opinion from
the user: lists of what changed, new tests, names, wording in the usual
style, and points that later steps had already handled. The few points that
did need the user were hard to find, and old entries were left behind when
phases were wrapped up.

**What changed:**

1. **A step's entry in *To review* holds only points that need the user.**
   A point needs the user only if it is one of these:
    - something only the user can do or check, such as a run outside the
      sandbox, a build of theirs, or a claim that the step could not test and
      that something depends on;
    - a decision about behaviour that the design leaves open, which users of
      the program see and which is not just a consequence of the design or of
      an existing pattern;
    - a changed or removed test that now checks less, with its reason;
    - something left broken or undone: a part of *Done when* that is not met,
      a check that did not run, or a bug found and not fixed, with the step
      that will handle it;
    - a refused command that was needed, and what was done instead.

   A step without such points gets no entry.
2. **For these groups, the AI takes its own recommendation** without asking
   the user, and writes them in the commit message instead of *To review*:
    - what changed, new tests, moved tests, and tests that only follow a new
      field, name or wording;
    - names, private helpers, the layout of modules, refactoring and file
      sizes;
    - wording of messages in the style of the existing ones;
    - small decisions that follow from the design, the conventions or an
      existing pattern;
    - points that a later step or a review finding already handles;
    - refused commands that were not needed;
    - a flaky test: the AI adds a step to the current phase that fixes it,
      before *All checks*. It chooses a design step if the fix needs a
      decision in the design, and otherwise an implementation step. In a
      phase run, the step's subagent names the flaky test in its report, and
      the orchestrator adds the step.
3. **The review of handed-over steps first removes these points** from older
   entries, taking the AI's recommendation, and tells the user in one line per
   entry what was removed. Only the remaining points are walked through.
4. **A phase is not wrapped up while *To review* has entries**, from whichever
   phase they came. The only exception is the entry of an open step in a later
   phase. The wrap-up stops and reviews them with the user first.

**Where:**

- *Finishing a step* (`procedures/finish-step.md`): *The tick*, and the new
  section *What needs the user* with both lists.
- *Running a phase* (`procedures/implement.md`): a step subagent writes only
  the points that need the user, a small decision goes in *To review* only
  if it is in that list, and the subagent's report names every flaky test it
  saw.
- *Reviewing the handed-over steps* (`procedures/review.md`): the AI takes its
  own recommendation first, and only tests that now check less are named.
- *The wrap-up* (`procedures/wrap-up.md`), step 1: *To review* must be empty.
- The work instructions (`claude.md`), *Documentation*: what *To review*
  holds, and that a phase is not wrapped up while it has entries.
