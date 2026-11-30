# Phase 1: workflow

This phase adapts another project's AI workflow for KnapSaC. The user agreed on
what to adopt before the phase started, so it has no design steps or design
check. Parts left for later are in
[unplanned work](../unplanned-work.md#workflow).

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
- [ ] 1I5: **Settings** (after 1I4). Set up the sandbox, the Git rules and the
  session start hook in `.claude/settings.json`. *Done when:* the user has
  reviewed and installed the settings, a new session prints the current step,
  and `cargo check --workspace` works in the sandbox.

  Note: the proposed settings are in `target/claude/implement/settings.json`,
  which Git ignores. A full `cargo clean` deletes them. They work, but were
  copied to `.claude/settings.local.json`, which Git also ignores. This replaced
  its only setting, `"enabledMcpjsonServers": ["graft"]`. Still to do:
    - The user copies the proposed settings to `.claude/settings.json` and
      restores the graft setting in `settings.local.json`. Then commit
      `.claude/settings.json`.
    - Check that a new session prints the current step and can use graft.
    - Run `cargo check --workspace` in the sandbox with a new, empty target
      directory. An earlier run passed, but everything was already built.
    - The sandbox adds placeholders such as `.bashrc`, `.mcp.json` and
      `.claude/agents` to `git status`. Never commit them. Check whether they
      also appear outside the sandbox. If so, the user can add the confirmed
      placeholders to `.git/info/exclude`.
- [x] 1I6: **Check scripts** (after 1I1, 1I3). Adapt `check_links.py` and
  `all_checks.py` from the other project. Leave out the checks for the game. A
  missing script or program must be reported as an error. `all_checks.py` must
  not run any tests until 2I1 allows it. Update the procedures to use the
  scripts. *Done when:* the link check finds a missing page, a missing section
  and a wrong path in a skill, and passes on this project. `all_checks.py` shows
  the result of each check and reports tests as not run.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

  Note: three of all checks fail because of Rust code from before this phase.
  *All checks* cannot be ticked until this is settled:
    - **Formatting:** existing files are not formatted with `rustfmt`.
    - **Clippy:** it stops at two warnings in `src/lib/src/utils.rs`. There may
      be more.
    - **API documentation:** the warnings in both crates include plain URLs and
      `<VALUE>` in `src/tool/src/options.rs`. `clap` also uses these comments for
      the help, so check the help after changing them.

  Recommendation: discuss these as review findings, and fix them in one step
  before *All checks*, without changing what the program does.

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
