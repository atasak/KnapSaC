# Phase 1: workflow

This phase adapts another project's AI workflow for KnapSaC. The user agreed on
what to adopt before the phase started, so it has no design steps or design
check. It does not change KnapSaC's code, only the workflow and its own scripts.
Parts left for later are in [unplanned work](../unplanned-work.md#workflow).

- [x] 1I1: **Instructions and procedures** (stands alone). Write the work
  instructions, the code conventions and the procedures. Leave out the parts
  that only apply to the other project. Make `doc/design/` the source of truth.
  *Done when:* the pages are in the book, and they forbid running the tests until
  2I1 allows it.
- [x] 1I2: **The plan** (after 1I1). Move the roadmap's tasks into phases, with
  one file per phase. Keep only the branch comparison in the roadmap. *Done
  when:* each task and open decision from the roadmap is in a phase, in the
  instructions or in unplanned work.
- [x] 1I3: **Skills** (after 1I1). Add a short skill for each procedure, which
  only refers to its page. *Done when:* each procedure has a skill with a correct
  path.
- [x] 1I4: **Session start hook** (after 1I2). Adapt `current-step.cjs` and its
  tests to this book. *Done when:* its tests pass, and it prints the first open
  step of this phase.
- [x] 1I5: **Settings** (after 1I4). Set up the sandbox, the Git rules and the
  session start hook in `.claude/settings.json`. *Done when:* the user has
  reviewed and installed the settings, a new session prints the current step,
  and `cargo check --workspace` works in the sandbox.
- [x] 1I6: **Check scripts** (after 1I1, 1I3). Adapt `check_links.py` and
  `all_checks.py` from the other project. Leave out the checks for the game. A
  missing script or program must be reported as an error. `all_checks.py` must
  not run any tests until 2I1 allows it. Update the procedures to use the
  scripts. *Done when:* the link check finds a missing page, a missing section
  and a wrong path in a skill, and passes on this project. `all_checks.py` shows
  the result of each check and reports tests as not run.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

  Note: the findings are in [To review](../to_review.md), with the decisions so
  far. The others still need to be discussed. Formatting, Clippy and API
  documentation fail because of older Rust code. This phase does not change
  KnapSaC's code, so they are
  [known failures](../procedures/all-checks.md#known-failures) that do not block
  *All checks* or *Wrap-up*. Step 3I4 fixes them.

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
