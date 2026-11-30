# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

Steps that the user asked to review together: what each one did, what to check,
any decisions, and anything left undone.

## Review findings

Findings from the current design check or full review.

Phase 1, full review. *Confirmed* means checked in the files or with a harmless
test. No deny rule was tried in Claude Code. How rules match comes from the
reviewer's reading of its documentation.

**Decisions so far:** the user agreed with the recommendations of R1 to R4, R6 to
R8, R10 to R13, R15, R16 and R18. They are planned together with the other
findings. For R16, the steps must also be put in an order that avoids the
problem. R5 (failing checks in older code) is planned as step 3I4, because there
is no coding in phases 1 and 2. R10 also settles that the workflow's own scripts may be fixed
in phase 1. For R9, graft will be **repaired and kept**, because it saves many
tokens as the project grows. R14 (use `--locked` in the Cargo checks) was
rejected, because an updated `Cargo.lock` is not a big problem. R17 (add missing
design points) is not needed, because each phase starts by adding its design
steps. R19 to R21 are not decided yet.

### Safety

- **R1: program tests can affect this repository (high, confirmed by reading).**
  The [rule for running the program](claude.md#tests) puts test packages in
  `target/claude/`, inside this repository. `Package::create` uses
  `Repository::discover`, which also searches parent directories. If `git init`
  was forgotten or failed, `add target/claude/implement/pkg` writes an empty
  `manifest.json` in KnapSaC's root and uses KnapSaC as the package. In phase 5,
  Git operations could commit to this repository or push it. The rule also ends
  when problem 1 is fixed, but `initialize` will still replace any registry, as
  intended. 2I2 does not test the parent repository case. To check, see
  `src/lib/src/utils.rs:5` and `Package::create`.
  *Recommendation:* make the rule permanent. For tests of the program and Git,
  use a new directory outside every repository, made with `mktemp -d` in
  `$TMPDIR`. Check the repository root and set the registry path explicitly
  before each run. Allow this under *Temporary files*, and add the parent
  repository case and its test to 2I2.
- **R2: sandboxed commands can change programs that later run outside the
  sandbox (high, write access confirmed).** In the sandbox,
  `find .claude/helpers /home/niek/.cargo -maxdepth 1 -writable` lists
  `current-step.cjs` and `~/.cargo/bin`. A dependency's build script could change
  the hook, which runs outside the sandbox in the next session, or a program that
  the user runs later. It could also create a `~/.cargo/config.toml`, unless a
  rule blocks that (not tested). The settings also allow reading any Cargo
  credentials. Whether there are any was not checked. `crates.io` is allowed,
  but downloads may not need it.
  *Recommendation:* block writes to `.claude/helpers`. In `~/.cargo`, allow
  writes only to `registry`, `git` and the cache and lock files that Cargo needs,
  and block reading credentials. Remove `crates.io` if downloads work without it.
  Test this in a new session, also with an empty cache. The AI proposes the
  settings, and the user installs them.
- **R3: no setting blocks `cargo test` (medium, missing rule confirmed).** Only
  the written rule forbids it, and sandboxed commands can be approved
  automatically. The sandbox does not reliably prevent the damage in problem 2.
  *Recommendation:* add `Bash(cargo test:*)` and `Bash(cargo t:*)`. Add their
  removal to 2I1. Keep the written rule, because other forms, such as
  `cargo +stable test`, still get through.
- **R4: the Git rules miss common forms (medium, from the documentation).** For
  example, `Bash(git commit -a:*)` does not match `git commit -am "x"`. Other
  forms that are not matched include `git add -u`, `git add ./`,
  `git reset -q --hard`, `git checkout -f`, `git checkout <path>`,
  `git switch --discard-changes`, `git stash push`, and options before the
  subcommand, as in `git -C . push`. `git restore:*` also blocks the harmless
  `git restore --staged`, but no procedure needs it.
  *Recommendation:* add rules for the common forms, such as
  `Bash(git commit -a*)`. Say in the work instructions that these rules catch
  mistakes but are not a security boundary. Do not add a hook that parses
  commands.

### Checks and dependencies

- **R6: `git2` 0.14.4 is outdated (medium; effect on KnapSaC unknown).** It
  builds `libgit2` 1.4.5. 0.21.0 is available. Its changelog says that 0.18.2
  fixed CVE-2024-24575 and CVE-2024-24577 by updating `libgit2` to 1.7.2. The
  advisories were not read, so it is unknown whether they affect KnapSaC, which
  calls `Repository::clone` and `Repository::discover`. Since 0.21.0, HTTPS and
  SSH are off by default. To check, run `cargo update --dry-run --verbose`.
  *Recommendation:* add a phase 3 step after 3I4 that reads the advisories,
  updates `git2` and enables HTTPS. Decide there whether SSH is needed. Test
  cloning and finding repositories locally. Ask the user before any test over
  HTTPS, because it needs the network.
- **R7: `clap` 3.2.25 is outdated (low).** 4.6.10 is available. According to the
  changelog, 4.0 removed `parse(from_os_str)`, which the code uses, and changed
  the help layout. 4.6 needs Rust 1.85.
  *Recommendation:* add a separate step at the start of phase 4, before the new
  commands. Compare the help before and after.
- **R8: `nanoid` 0.4.0 is outdated (low).** 0.5.0 is available and uses `rand`
  0.9. The change in output that its changelog mentions is for seeded
  generators. The code only uses `nanoid!()`, for the directory names of
  downloads. The sources did not confirm that the default format is unchanged.
  *Recommendation:* decide in phase 5's design whether the name still needs
  `nanoid`. If so, update it in its own step and check the format.

### Scripts and tools

- **R9: graft has no tools (medium, reproduced; found in 1I5).** `/mcp` showed
  graft as "no tools · connected". The project had no index. In a temporary copy
  of the code, `graft mcp <dir>` (graft 0.21.1) offered no tools without an index
  and six tools after `graft build`. With `graft mcp --brains`, it offers no
  tools in this project, even with an index. That option only serves a paired
  Trail workspace.
  *Done:* built the index in `graft/` with
  `graft build --no-gitignore --no-ignore`, and added `/graft/` to `.gitignore`.
  This needs no API key and does not use an LLM. `graft mcp` now offers six tools
  for this project when started directly.
  *Still to do:* the user reconnects graft in `/mcp` and checks that its command
  does not use `--brains`. Find out where graft is configured, because `/mcp`
  names the project's `.mcp.json`, but the Read tool does not find that file.
  Then the AI calls one of the tools. Also describe how to build the index in the
  work instructions, because a new clone does not have one.
- **R10: the hook can wrongly say that a phase is finished (medium,
  reproduced).** `report` in `.claude/helpers/current-step.cjs` says that every
  step is ticked for an empty phase file, for `* [ ] 1I1: …`, and for a ticked
  step with an open indented part. No test covers these cases or checks the
  format of the real files.
  *Recommendation:* only report a finished phase if *Wrap-up* is ticked and no
  checkbox is open at any level. Otherwise, say that the file was not
  understood. Test these cases, and the real files' format without depending on
  the current step.
- **R11: `check_links.py` misses problems (medium, confirmed unless noted).**
    - It does not check the paths in backticks in the root `CLAUDE.md`, including
      the path to the work instructions.
    - Its pattern does not match links with a title, links in angle brackets or
      reference links. From reading the code, a line that starts with inline code
      in three backticks is taken as the start of a code block.
    - It does not compare the pages with `doc/SUMMARY.md`, or check that each
      procedure has its own skill with the correct page (found by reading).

  *Recommendation:* add these checks. Report unsupported link forms as errors
  instead of supporting them all, and handle code blocks correctly.
- **R12: `/design` does not show the points under *Design steps* (low,
  reproduced).** `node .claude/helpers/current-step.cjs --design` prints only the
  checkbox for phase 3, because its points are not indented. The normal output
  uses the same function.
  *Recommendation:* for *Design steps*, print everything up to the next checkbox,
  and update the test.
- **R13: placeholders can hide new files in the hook's output (low,
  confirmed).** In the sandbox, the placeholders can fill its 15 lines for
  changes. The automatic hook runs outside the sandbox and is not affected.
  *Recommendation:* leave out untracked device files by checking the file type,
  not by using a list of names.
- **R15: a missing tool can be shown as failed (low, confirmed by reading).**
  `all_checks.py` shows "not run" only if a command cannot start. If Cargo
  starts but Clippy or `rustfmt` is missing, the result is **FAILED**. The exit
  code is still 1.
  *Recommendation:* explain this in the procedure instead of adding more checks.

### Plan and procedures

- **R16: phase 3 may leave the program unable to compile (medium, gap
  confirmed).** 3I1 replaces the data model, but the new commands start in 4I1.
  No step says how the old program keeps compiling, when its commands are
  removed, or what happens to `initialize`. Checks may not fail between phases.
  All nine current commands use the old `Registry`. `add`, `remove` and `search`
  also exist in the new design, where they work differently. The registry formats
  are incompatible, so old and new commands must never use the same file.
  *Agreed:* add these questions to *Existing data and commands* in phase 3,
  require steps for the answers, and reorder the steps to avoid the problem.
  *Proposed order (not decided yet):*
    1. 3I1 to 3I3 build the new data model **next to** the old code. The program
       keeps using only the old code, so it always compiles.
    2. Phase 4 starts with a new step, 4I5. In one change, it removes all old
       commands and the old data model, and makes the program use the new
       registry. What happens to `initialize` follows the design. The `clap`
       update (R7) comes next, so the old commands do not need to be updated.
    3. 4I1 and later steps add the new commands. `download` is not available
       again until 5I7.

  The design decision about the current commands, or about the refactor branch,
  can still change this order.
- **R18: the wrap-up does not check `settings.local.json` (low, confirmed).** Its
  `git status` and `git diff` do not show this ignored file, which tools can
  change. To check, run `git check-ignore -v .claude/settings.local.json`. It is
  ignored by the user's own Git configuration, not by the project.
  *Recommendation:* read the file separately during the wrap-up, and add it to
  `.gitignore`.
- **R19: failures from older code can block every tick (low, confirmed by
  reading).** [Finishing a step](procedures/finish-step.md) requires its checks
  to pass, but does not allow unrelated fixes. The work instructions only allow
  failures that the step causes. The
  [known failures](procedures/all-checks.md#known-failures) are now an exception,
  but only those three, and only until 3I4. Later failures, for example after a
  Clippy update, can still block a step.
  *Recommendation:* for later failures between steps, also allow the tick if the
  failure already existed, the step adds no new ones, and the failure and the
  step that will fix it are recorded.
- **R20: some design files are never cleaned up (low, confirmed by reading).**
  Only the design check cleans `target/claude/design/`, but a full review can add
  design steps after it. The wrap-up only cleans `implement/`.
  *Recommendation:* make the wrap-up clean both, except for files that a planned
  step or another phase still needs.
- **R21: wording (low, confirmed).** `plan/index.md` says that phases 3 to 7 have
  design steps, but phase 7 has none. The design check and full review only
  remove *planned* findings, not rejected ones.
  *Recommendation:* write "3 to 6", and "decided" instead of "planned".
