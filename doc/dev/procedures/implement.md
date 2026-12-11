# Running a phase

This runs a phase's implementation steps one after another, without the user,
and stops only for what the AI cannot decide. It starts when the user asks for
it, once the phase's *Design check* is ticked, or in a phase without design
work. In Claude Code: `/implement`.

## The orchestrator and the steps

- **One orchestrating session runs the phase.** It does no step itself. It keeps
  only the short reports of the steps, so that its context stays small, and it
  is the session that talks to the user.
- **Each step runs in a fresh subagent**, in the foreground, one at a time, so
  that no step builds on another step's conversation (see
  [Work sessions](../claude.md#work-sessions)). The orchestrator names one step,
  such as "do 11I3", or "apply the stash `11I5: …` and finish 11I5 with this
  decision". The subagent reads the [work instructions](../claude.md), does the
  step, and [finishes](finish-step.md) it. It does not stop for a review, but
  writes the points that need the user under *Steps* in
  [To review](../to_review.md) (see
  [What needs the user](finish-step.md#what-needs-the-user)).
- **The report** to the orchestrator is short: done, with the commit, or
  waiting, with the question, the options, a recommendation and the stash's
  message. It also names every refused command, exactly as it was run, and what
  the step did instead, and every flaky test it saw, for which the
  orchestrator adds a step (see
  [What needs the user](finish-step.md#what-needs-the-user)).
- **The order is the phase file's.** A waiting step is skipped, and so is every
  step that depends on it, directly or through other steps (see the dependencies
  in [Writing steps](../plan/index.md#writing-steps)). A step that names no
  dependencies first checks what it builds on, and waits with a note if a
  waiting step holds it back.
- **Before each step,** the orchestrator reads the open steps of the phase file
  again, and notes the uncommitted files in `git status --short`. It gives this
  list to the subagent: their changes are not the step's, and stay out of its
  commit and its stash.
- **A design step in the run's path**, such as one added during the run, is left
  for the user, like a waiting step. The full review starts only after it is
  done.
- **Starting again**, after a stopped run or a usage limit, needs nothing from
  the earlier run. The open steps, the notes under their checkboxes and
  `git stash list` show where the run stands.

## Small and big decisions

The test: would undoing it later cost more than a small fix, or does it change
something outside the step?

- **A small decision** is made by the step. It goes in
  [To review](../to_review.md) only if it is in
  [What needs the user](finish-step.md#what-needs-the-user), and otherwise in
  the commit message:
    - names inside the step's code that are not in the design or the glossary;
    - the shape of a test, or more tests;
    - changing or removing an existing test, each with its reason. Never to get
      past a failure while the design still requires what the test checks: that
      is a bug to fix;
    - a temporary solution between steps, if the code names the step that
      removes it, and nothing in it is a big decision;
    - private helpers, and the layout inside a module;
    - fixing a failing check;
    - an outdated sentence in a page, where the design clearly means otherwise;
    - splitting a step that turns out to be larger than planned. The parts are
      named in the phase file, as described in
      [Writing steps](../plan/index.md#writing-steps).
- **A big decision** makes the step wait for the user:
    - a missing or contradicting point in the design. The step adds a design
      step to the phase file;
    - a public interface that differs from the step's plan;
    - a name that enters the design or the [glossary](../../glossary.md);
    - a new dependency that the step, the design or the
      [conventions](../conventions.md) do not name;
    - a change to a format that is stored on disk, such as `KnapSaC.lock`, the
      package index or the cache;
    - a change to the checks on data from files, users or other programs;
    - a change to the command-line interface that the
      [design](../../design/command-line-interface.md) does not describe.

## Waiting for a decision

A waiting step leaves the working tree as it found it, so that the run can go
on with the other steps.

- **Add a note under its checkbox** in the phase file: the question, the options
  with a recommendation, what is done and what is left, the changed files, and
  the stash's message. The step stays open.
- **Stash its changes by path**, never the whole tree:
  `git stash push -u -m "11I7: waiting for <question>" -- <files>`. The files
  are the ones the step changed, from `git status`, without the files that were
  already uncommitted before the step. The phase file and
  [To review](../to_review.md) are not stashed, so that the note stays visible.
- **If a file also holds changes that are not the step's,** do not stash it.
  The run stops, and the orchestrator tells the user.
- **Find a stash by its message**, never by a number remembered from earlier,
  because the numbers shift. `git stash list --fixed-strings --grep="<message>"
  --format=%gd` prints its current name.
- **Apply a stash, never pop it,** with `git stash apply <name>`. It stays
  until the phase's [wrap-up](wrap-up.md).
- **After the decision,** the orchestrator gives the step to a fresh subagent,
  which applies the stash on top of the later steps' commits. It resolves a plain
  conflict itself. A conflict that needs a decision is a decision like any
  other. Before applying, it lists the stash's files with
  `git stash show --name-only --include-untracked <name>`, because they belong
  in the step's commit.

## Where the run stops

- **Every implementation step is ticked:** the [full review](full-review.md)
  runs in a fresh subagent. Its findings go in [To review](../to_review.md), not
  yet discussed. Then the run stops, and the orchestrator discusses the findings
  with the user.
- **Every step left waits** on a decision, directly or through a dependency: the
  run stops without the full review.
- **A step waits**, with a note and a stash as above, on:
    - a big decision;
    - a failing check that it cannot fix after a few tries;
    - a refused command, or one that would need the user's approval. It never
      works around a refusal (see [Tools](../claude.md#tools)).
- **A usage limit does not end the run.** At its start, the orchestrator
  schedules a recurring `/implement` in its own session, every 30 minutes, unless
  the session already has one. In Claude Code this is a scheduled task that only
  lives as long as the session. It only fires while the session is idle, so it
  starts the run again after a turn that ended on the limit. The orchestrator
  deletes it when the run stops.

## Reaching the user

The user may be away. The orchestrator reaches them with a push notification,
which arrives on their phone while Remote Control is connected. They answer in
the same session.

- **When:** once for each big decision that a step waits on, while the run goes
  on, so that an early answer brings the step back into the run. And once when
  the run stops, with the reason. Small decisions never notify.
- **What:** one line of less than 200 characters, with the step, the question
  and the recommendation. For example: `11I7 waits: keep the old option name?
  Recommend no. Run goes on.` The whole question is written in the session at
  the same time.
- **An answer** is handled between two steps. The orchestrator gives the waiting
  step to a fresh subagent with the decision.

## When the user is back

The orchestrator says which steps are done, which the user reviews in
[To review](../to_review.md) (with [`/review`](review.md)), which steps wait
and on what, and whether the full
review's findings are ready. It asks at most 5 decisions at a time, each with a
recommendation (see [Discussing things](../claude.md#discussing-things)).
