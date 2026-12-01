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

- [x] **Full review** (*Procedures* in doc/dev/claude.md).

- [x] 1I7: **Safe program and Git tests** (stands alone; R1). The current rule
  puts test packages inside this repository. KnapSaC also searches parent
  directories for a repository, so a failed `git init` could make it change
  KnapSaC's own files. Change the rules in the work instructions and at the start
  of phase 5:
    - The rule for running the program is permanent. It does not end when
      problem 1 is fixed, because `initialize` still replaces any registry.
    - Tests of the program and Git use a new directory outside every repository,
      made with `mktemp -d` in `$TMPDIR`. *Temporary files* allows this.
    - Before each run, check which repository root Git finds, and set the
      registry path explicitly.

  *Done when:* these rules are the same everywhere, and none of them puts such a
  test inside this repository.
- [ ] 1I8: **Safer settings** (after 1I5; R2, R3, R4). Propose new settings in
  `target/claude/implement/settings.json`. **The user reviews and installs them.**
    - **Sandbox:** block writes to `.claude/helpers`, because the hook there runs
      outside the sandbox. In `~/.cargo`, allow writes only to `registry`, `git`
      and the cache and lock files that Cargo needs, so not to `bin` or the
      configuration. Block reading Cargo credentials. Remove `crates.io` if
      downloads work without it.
    - **Tests:** deny `cargo test` and `cargo t`. Keep the written rule, because
      other forms, such as `cargo +stable test`, still get through.
    - **Git:** also deny the common forms that the rules miss, such as
      `git commit -am`, `git add -u`, `git add ./`, `git reset -q --hard`,
      `git checkout -f`, `git checkout <path>`, `git switch --discard-changes`,
      `git stash push` and `git -C . push`. Check that the procedures' own
      commands still work. Say in the work instructions that these rules catch
      mistakes but are not a security boundary. Do not add a hook that parses
      commands.

  *Done when:* the user has installed the settings. In a new session, the hook
  prints the current step, and the sandbox cannot write to `.claude/helpers` or
  `~/.cargo/bin`. Cargo can build and check for updates, and can download into an
  empty cache. Only test the deny rules with commands that do no harm if a rule
  does not work. **Never use `cargo test` for this.** Compare its rules with
  Claude Code's documentation instead.

  **Note: not finished.**
    - **Done:** the proposal is in `target/claude/implement/settings.json`, which
      Git ignores. Its rules were compared with Claude Code's documentation and,
      by reading, with the procedures' commands. The user has agreed to the
      choices and installed the proposal.
    - **Left:** do the checks under 1I8 in [To review](../to_review.md#steps) in
      a new session. Read the problem with `~/.cargo` there first. Then commit
      `.claude/settings.json` and tick the step.
    - **Changed files:** `.claude/settings.json` (not committed),
      `doc/dev/claude.md` (*Tools*), `doc/dev/to_review.md` and this file.
    - **Open decisions:** what the user changes in `~/.claude/settings.json`. It
      allows writing to all of `~/.cargo`, and access to `crates.io`, so checks 2
      and 3 failed. Add `crates.io` again only if the download check needs it.
- [x] 1I9: **Reliable session start hook** (after 1I4; R10, R12, R13). Fix
  `.claude/helpers/current-step.cjs`:
    - Only report a finished phase if *Wrap-up* is ticked and no checkbox is open
      at any level. Otherwise, say that the file was not understood. It now
      reports a finished phase for an empty file, for `* [ ] 1I1: …`, and for a
      ticked step with an open indented part.
    - For *Design steps*, print everything up to the next checkbox, with and
      without `--design`. It now leaves out the points, because they are not
      indented.
    - Leave out the sandbox's placeholders. Recognize untracked device files by
      their type, not by a list of names, so that a real `.mcp.json` is shown.

  *Done when:* the tests cover each of these cases and the format of the real
  `doc/SUMMARY.md` and phase files, without depending on the current step. The
  hook shows the points of phase 3 with `--design`.
- [x] 1I10: **Complete link check** (after 1I6; R11). Extend `check_links.py`:
    - Check the paths in backticks in the root `CLAUDE.md`.
    - Report links with a title, links in angle brackets and reference links as
      unsupported.
    - Handle code blocks correctly. A line that starts with inline code in three
      backticks does not start a code block.
    - Check that every page in `doc/` is in `doc/SUMMARY.md`, and that each
      procedure has its own skill with the correct page.

  Update the description in [all checks](../procedures/all-checks.md). *Done
  when:* the script finds a made-up example of each problem, and passes on this
  project.
- [x] 1I11: **Clearer procedures** (after 1I6; R15, R18 to R21).
    - **All checks:** explain that a missing Clippy or `rustfmt` can be shown as
      **FAILED**, because Cargo itself does start. It never counts as passed.
    - **Wrap-up:** read `.claude/settings.local.json` separately, because Git
      ignores it, and report unexpected changes. Add it to `.gitignore`. Clean
      both `target/claude/design/` and `target/claude/implement/`. Keep files that
      a planned step or another phase still needs.
    - **Finishing a step:** a check that already failed before the step does not
      block the tick if the step adds no new failures, and the failure and the
      step that will fix it are recorded. It must be fixed before the phase ends,
      except for the
      [known failures](../procedures/all-checks.md#known-failures). Make the work
      instructions match.
    - **Wording:** the design check and full review remove *decided* findings,
      not only *planned* ones. In the [plan](index.md), the design steps of
      phases 3 to 6 revise their steps, not 3 to 7.

  *Done when:* the pages say this, do not contradict each other, and
  `git check-ignore -v .claude/settings.local.json` names the project's
  `.gitignore`.
- [x] 1I12: **Graft** (stands alone; R9). Make graft's MCP tools work, and keep
  graft. It had no tools because the project had no index. The index has been
  built, and Git ignores it. `graft mcp` now offers six tools when started
  directly, and the command line works. The tools were still missing in the
  session in which the index was built.
    - The user reconnects graft or starts a new session. If it still has no
      tools, look at its command and config location in `/mcp`. With `--brains`,
      it has no tools in this project, even with an index. `/mcp` names the
      project's `.mcp.json`, but the Read tool does not find that file.
    - Do not run `graft init`. It adds hooks to the reviewed settings and, without
      `--no-global`, to the user's settings for all projects. The user decides
      about any change to the configuration. If the project needs a real
      `.mcp.json`, also update the rule about the sandbox's placeholders.
    - Describe in the work instructions how to build the index in a new clone,
      with `graft build --no-gitignore --no-ignore`.

  *Done when:* the AI has used one of graft's MCP tools in a session, and the
  work instructions describe how to build the index.

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
