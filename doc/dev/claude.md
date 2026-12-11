# Work instructions

How we work on KnapSaC. Read this page first in every session. "I" and "me"
mean the user; "you" means the AI.

- The design in [`doc/design/`](../design/README.md) is the **source of truth**.
  The thesis is background.
- The [code conventions](conventions.md) say how code is written.
- The [implementation plan](plan/index.md) holds all planned work.
- The [procedures](#procedures) are read when they run.

## Steps and phases

- **All work is in phases.** Their order is their order in `doc/SUMMARY.md`,
  not their numbers. A new phase takes the next free number.
- **A phase contains, in this order:** *Design steps*, the done steps, the open
  design steps, *Design check*, the open implementation steps, *Full review*,
  the steps from that review, *All checks* and *Wrap-up*. A phase without design
  work has no *Design steps* or *Design check*.
- **A phase with design work starts with its *Design steps* item.** What is
  already known is listed below it as points with a bold title. When the phase's
  design starts, we turn these points into design steps together. Tick the item
  when I approve those steps. Implementation steps already in the phase are a
  starting point, which the design steps revise.
- **Design steps change only documents.** Any code, tests or dependencies they
  need become implementation steps. Tick a design step only when the documents
  describe its topic and I have approved them.
- **Only implement what has been designed.** If something is missing, stop and
  say what. Ask me, with a recommended option first, or add a design step.
- **No implementation before the design check.** This includes fixes for bugs
  found during design work, which become implementation steps. It does not apply
  to a phase without a design check.
- **No coding in phases 1, 2 and 10**, unless the phase itself cannot be
  completed without it. Changes and fixes to KnapSaC's code start in phase 11.
- **Keep steps small.** A step is one coherent piece of work with its tests and
  documents. Split it if it turns out to need a decision.
- **But do not make more steps than needed.** When planning, combine work that
  changes the same code or documents, or that is too small to review on its
  own, such as the fixes from a review, into one step. Keep work apart only if
  one part needs the result or a decision of another first, or if together it
  would be too much for one session.
- **Stop after each step** for my review, unless I ask for several at once.
- **Tick an implementation step as soon as it is done**, without waiting for my
  approval. If something is wrong, I untick it or we add another step.
- **A check may fail between steps, but not between phases.** If a step leaves
  a check failing, its *Done when* names the failure and the step in the same
  phase that will fix it. This also applies
  if the check already failed before the step. Such a failure does not block the
  tick if the step adds no new failures. The exact rules are in
  [finishing a step](procedures/finish-step.md#the-checks).
- **Finished phases do not change** (see [their index](done/index.md)).
- **Commit after every step**, as described in
  [finishing a step](procedures/finish-step.md#the-commit). I allow this without
  asking each time, but **only on a branch other than `main`**. Planning and
  review changes get their own commits. **I do every push.**

How to name and write steps is in [Writing steps](plan/index.md#writing-steps).

## Procedures

In Claude Code, each procedure is also a skill with the same name.

| Procedure | When |
|---|---|
| [Designing a step](procedures/design.md) (`/design`) | When I ask for the next design step |
| [Design check](procedures/design-check.md) (`/design-check`) | When a phase's design steps are done and every earlier phase is wrapped up |
| [Finishing a step](procedures/finish-step.md) (`/finish-step`) | After every step, and every planning or review change |
| [Full review](procedures/full-review.md) (`/full-review`) | When a phase's implementation steps are done |
| [All checks](procedures/all-checks.md) (`/all-checks`) | During the full review, and at the *All checks* item |
| [Wrap-up](procedures/wrap-up.md) (`/wrap-up`) | After *All checks* |
| [Running a phase](procedures/implement.md) (`/implement`) | When I ask for it, once a phase's design check is done |
| [Reviewing the handed-over steps](procedures/review.md) (`/review`) | When I ask for it |

**Parallel sessions:** one session may run a phase while another plans or
designs. The planning session changes only:

- the phase files of phases that are not running;
- [unplanned work](unplanned-work.md);
- [the design draft](design-draft.md), for everything that is later moved into
  the design, the work instructions or the procedures;
- `doc/SUMMARY.md` and the [plan's index](plan/index.md), when I allow it.

Both sessions commit only their own files, by path. I tell the running session
about the parallel one.

## Discussing things

- **Ask at most 5 questions or decisions at a time**, each with a
  recommendation. This includes review findings.
- **Describe the exact situation** when you raise a problem: the command, the
  files and their contents involved, what happens, why it is wrong, and how
  to check it.

## Documentation

- **When a gap in the design is settled, update the design page.** If the result
  differs from the thesis, briefly say how, next to the new text.
- **Do not add other history to design and convention pages**, such as dates or
  step numbers. Git and the finished phases contain the history. References to
  the thesis are allowed. So is a rejected alternative that may come up again.
- **Keep the [user guide](docs.md#the-user-guide) up to date.** A step that
  changes what the guide describes updates the guide, and runs its changed
  examples again.
- **Put ideas for later in [unplanned work](unplanned-work.md).** Delete an item
  when it is planned or decided.
- **[To review](to_review.md)** holds review findings, and the points of
  finished steps that need me (see
  [What needs the user](procedures/finish-step.md#what-needs-the-user)).
  Remove entries once they have been dealt with. A phase is not wrapped up
  while it has entries (see [the wrap-up](procedures/wrap-up.md)).
- **Update `doc/SUMMARY.md`** when a page is added, moved or removed.
- **Add new terms to the [glossary](../glossary.md)** in the step whose design
  brings them, and remove terms that are no longer used.
- **Draw diagrams with Mermaid**, as described in
  [Building the docs](docs.md#diagrams).

## Tests

- **Only run the program when it is built without `real-directories`,** with
  `KNAPSAC_TEST_DIR` set to a new directory made with `mktemp -d` (see
  [restricted file access](../design/file-access.md)). This rule is permanent:
  tests never touch real files. A build with the feature has no checks at all.
- **Never test Git operations on this repository or a real remote.** Use
  temporary local repositories, also as remotes. Blocking `git push` for the AI
  does not block a push made by KnapSaC itself.
- **Test the program and Git in a new directory outside every repository.** Make
  it with `mktemp -d "$TMPDIR/knapsac-XXXXXX"`, and keep all files for the test
  in it, including the cache, packages and remotes. Never put them inside this
  repository, not even in `target/claude/`. KnapSaC and Git also search parent
  directories for a repository, so after a failed `git init` they could change
  KnapSaC's own files. Automated tests follow the
  [conventions](conventions.md#tests).
- **Before each run of the program or a Git test:**
    - Check which repository root Git finds, with
      `git -C <directory> rev-parse --show-toplevel` for each directory that the
      run uses. For a bare repository, use `--absolute-git-dir` instead. The
      result must be the intended test repository in the new directory. If there
      should be no repository, Git must say that it found none. Otherwise, do not
      run the test. Also do this for the new directory itself, before `git init`.
    - Set `KNAPSAC_TEST_DIR` explicitly, to the absolute path of the new
      directory. Do not rely on an existing environment variable.
- **The tests with the real `sac2c`**, whose names start with
  `with_the_real_sac2c`, are skipped when no `sac2c` is in `PATH`. Run them
  with `dev/scripts/with_sac2c.sh cargo test --no-fail-fast with_the_real_sac2c`.
  The script puts `sac2c` in `PATH`, with a `sac2crc` of its own in
  `$TMPDIR`, so that it also runs inside the sandbox: `sac2c`'s own `sac2crc`
  makes its temporary directories in `/tmp`, and finds the standard library
  through `~/.sac2crc`, which the sandbox does not allow. By default it uses
  `sac2c` from the submodule `vendor/sac2c` and the standard library from
  `vendor/stdlib`, built in `target/sac/`. When these builds are missing, for
  example after `cargo clean`, it builds them first, inside the sandbox,
  which takes a long time: run it in the background. Their builds write into
  `~/.sac2crc`, so the script gives them `target/sac/home` as `HOME`.
  `KNAPSAC_SAC2C_BUILD` and `KNAPSAC_STDLIB_BUILD` name other builds, such as
  `../sac2c/build_p`, which the script does not build. The start of the
  script says how it works.

## Tools

- **The checks:** `dev/scripts/all_checks.py` runs
  [all checks](procedures/all-checks.md). The link check is a separate Rust
  package in `dev/link_check/`, with its own workspace, so that its
  dependencies stay out of KnapSaC. Its tests run it on the example projects in
  `dev/link_check/tests/examples/`.
- **Graft** finds code with an index in `graft/`. Git ignores this directory, so
  each clone needs its own index. In Claude Code, graft's MCP tools have names
  that start with `mcp__graft__`, and may have to be loaded with ToolSearch first.
  `graft_find_code` only gives the best matches, so it can miss the right code.
  To find every match in the indexed files, use `graft_find_all`.
    - **In a new clone,** build the index in the project's root, with
      `graft build --no-gitignore --no-ignore`. The options prevent graft from
      adding `graft/` to `.gitignore`, which already contains it, and from writing
      a `.ignore` file for ripgrep. Graft updates an existing index before it
      answers a question about the code. `graft_check_freshness` can suggest
      `graft build --deep`, which uses an LLM, or committing `graft/`. Do neither.
    - **If the tools are missing,** check that the index exists, and build it if
      needed. Then ask me to reconnect graft or start a new session. If there are
      still no tools, I look at graft's command and config location in `/mcp`.
      With `--brains`, it has no tools in this project, even with an index. The
      `graft` command can be used in the meantime.
    - **Never run `graft init`.** It adds hooks to the reviewed settings and,
      without `--no-global`, to my settings for all projects. I decide about any
      change to the configuration.
- **Temporary files** go in `target/claude/design/` or
  `target/claude/implement/`. Files for testing the program or Git go in a new
  directory in `$TMPDIR` instead, as described under [Tests](#tests). Remove only
  files that you created, or tracked files that the step says to remove.
- **Edit the repository's files with the file tools.** A script may make a
  mechanical change to many files. Check `git status` and the diff afterwards.
- **Use simple shell commands:** one command per call, without loops, `;`, `&&`
  or a variable in front. A pipe into a filter such as `head` is fine. Quote
  patterns that contain `*`.
- **The Git rules in `.claude/settings.json` catch mistakes, but are not a
  security boundary.** They compare the text of a command with patterns. Other
  forms still get through, such as a Git command in a script. If a command is
  not blocked, that does not mean that it is allowed. The rules on this page
  still apply.
- **Use `git switch` for branches, not `git checkout`.** A pattern cannot tell
  `git checkout <path>`, which discards changes, from `git checkout <branch>`.
- **If a command is refused, tell me.** We then decide whether it was needed, and
  whether I run it or add an exception. Do not work around the refusal.
- **Stage files by path.** Never use `git add .`, `git add -A` or
  `git commit -a`.
- **Never commit the sandbox's placeholders**, such as `.bashrc`, `.mcp.json` and
  `.claude/agents`. Inside the sandbox, `git status` lists them as untracked, but
  they are device files that do not exist outside it. Do not add them to an
  ignore file, because that could hide a real file later.
- **Never discard uncommitted work**, for example with `git reset --hard`,
  `git clean`, `git checkout --` or `git restore`. The working tree may contain
  my own changes. Leave them alone.

## Submodules

- **`vendor/` holds three submodules**, which pin the commits that the checks
  use: `vendor/sac2c` (a tag of `sac2c`), `vendor/stdlib`
  ([SacBase/Stdlib](https://github.com/SacBase/Stdlib)) and
  `vendor/integrationtests`
  ([SacBase/IntegrationTests](https://github.com/SacBase/IntegrationTests)).
- **Changes to the standard library and IntegrationTests go into their branch
  `knapsac`**, in the upstream repository, so that others can try them before
  they are merged. Never commit in `vendor/sac2c`: changes to `sac2c` go
  upstream separately, and the submodule moves to a newer tag.
- **Commit in a submodule only on `knapsac`**, and stage files by path, as in
  KnapSaC itself. A step commits in the submodule first. KnapSaC's commit for
  the step then stages `vendor/<name>` by path, so that it points to the new
  commit.
- **I do every push, the submodule's first.** Push its branch `knapsac`, then
  KnapSaC. This repository has `push.recurseSubmodules` set to `check`, so
  that `git push` refuses when a commit that KnapSaC points to is not on the
  submodule's remote.
- **Tests use the submodules without the network, and write only into their
  own repositories.** A build without `real-directories` refuses remotes that
  are not local (see [restricted file access](../design/file-access.md#git)).
  A test therefore takes each package from the commit that its submodule has
  checked out, so that it uses exactly the pinned commit, also one that is not
  pushed yet, and never uncommitted changes:
    - First it checks that `git -C vendor/<name> rev-parse --show-toplevel`
      is the submodule itself. In a clone where the submodule is not set up,
      `vendor/<name>` is an empty directory, and Git would find KnapSaC's own
      repository instead.
    - It makes a bare repository in its test directory, and fetches the
      submodule's `HEAD` into it as `refs/heads/knapsac`, with the test
      directory's own Git environment. The command runs in the bare
      repository and only reads from the submodule, so none of the
      submodule's hooks run and nothing in it changes.
    - For the project, IntegrationTests, it clones the submodule into its
      test directory, after the same check, and removes the clone's `.git`.
      In its copy, it replaces the `git` URL of the standard library with
      the bare repository, and keeps `branch = "knapsac"`. Like a user's
      build, this uses the central cache and a branch locked to a commit; a
      path dependency would skip both.

## Work sessions

- **Use a fresh context for each implementation step.** I clear the context after
  a step is handed over. When [running a phase](procedures/implement.md), each
  step gets its own subagent. Design work and discussions of findings stay in the same
  session until everything is decided.
- **Do not leave anything important only in the conversation.** Before you hand
  over a step, record decisions in the design or phase file, findings in
  `to_review.md`, and ideas in `unplanned-work.md`.
- **If a step stops halfway**, add a note under its checkbox: what is done, what
  is left, which files changed, and which decisions are open. Remove the note
  when the step is ticked.
- **The session start hook** (`.claude/helpers/current-step.cjs`) prints the
  current step and the uncommitted changes. It leaves out the sandbox's
  placeholders, which it recognizes by their file type. If it does not
  understand the phase file, it says so. It is set up in
  `.claude/settings.json`. It depends on the format in
  [Writing steps](plan/index.md#writing-steps) and on the plan's list in
  `doc/SUMMARY.md`. If either changes, update the hook and its tests too. The
  tests also check the format of the real files. Run them with
  `node --test .claude/helpers/current-step.test.cjs`.
