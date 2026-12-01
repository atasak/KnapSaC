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
- **No coding in phases 1 and 2**, unless the phase itself cannot be completed
  without it. Changes and fixes to KnapSaC's code start in phase 3. Until then,
  some [known failures](procedures/all-checks.md#known-failures) are allowed.
- **Keep steps small.** A step is one coherent piece of work with its tests and
  documents. Split it if it turns out to need a decision.
- **Stop after each step** for my review, unless I ask for several at once.
- **Tick an implementation step as soon as it is done**, without waiting for my
  approval. If something is wrong, I untick it or we add another step.
- **A check may fail between steps, but not between phases**, except for the
  known failures. If a step leaves any other check failing, its *Done when* names
  the failure and the step in the same phase that will fix it. This also applies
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

Running a whole phase unattended and working in parallel sessions are **not**
part of this workflow yet. See [unplanned work](unplanned-work.md#workflow).

## Discussing things

- **Ask at most 5 questions or decisions at a time**, each with a
  recommendation. This includes review findings.
- **Describe the exact situation** when you raise a problem: the command, the
  files and registry contents involved, what happens, why it is wrong, and how
  to check it.

## Documentation

- **When a gap in the design is settled, update the design page.** If the result
  differs from the thesis, briefly say how, next to the new text. Remove the
  entry from *Gaps and contradictions*.
- **Do not add other history to design and convention pages**, such as dates or
  step numbers. Git and the finished phases contain the history. References to
  the thesis are allowed. So is a rejected alternative that may come up again.
- **Put ideas for later in [unplanned work](unplanned-work.md).** Delete an item
  when it is planned or decided.
- **[To review](to_review.md)** holds review findings, and steps that I asked to
  review together. Remove entries once they have been dealt with.
- **Update `doc/SUMMARY.md`** when a page is added, moved or removed.
- **Keep [What is implemented](implemented.md) and
  [Known problems](problems.md) up to date** in the step that changes them.

## Tests

- **Do not run `cargo test`, in any form, until step 2I1 allows it.** The unit
  tests and documentation tests can overwrite and delete files in the system's
  temporary directory, and some clone from GitHub
  ([problem 2](problems.md#2-the-tests-affect-files-outside-the-project)). The
  sandbox does not reliably prevent this. `cargo check` and `cargo clippy` with
  `--all-targets` are fine, because they compile the tests without running them.
- **Only run the program with a temporary registry and temporary packages.**
  This rule is permanent. It does not end when
  [problem 1](problems.md#1-add-and-download-overwrite-manifestjson) is fixed,
  because `initialize` still replaces any registry.
- **Never test Git operations on this repository or a real remote.** Use
  temporary local repositories, also as remotes. Blocking `git push` for the AI
  does not block a push made by KnapSaC itself.
- **Test the program and Git in a new directory outside every repository.** Make
  it with `mktemp -d "$TMPDIR/knapsac-XXXXXX"`, and keep all files for the test
  in it, including the registry, packages and remotes. Never put them inside this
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
    - Set the registry path explicitly, as an absolute path in the new directory.
      Give it as an argument, such as `-r`. Do not rely on an existing
      environment variable or a default path.

## Tools

- **The check scripts** are in `dev/scripts/`: `check_links.py` and
  `all_checks.py`, which runs [all checks](procedures/all-checks.md).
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
- **The test and Git rules in `.claude/settings.json` catch mistakes, but are not
  a security boundary.** They compare the text of a command with patterns. Other
  forms still get through, such as `cargo +stable test` or a command in a script.
  If a command is not blocked, that does not mean that it is allowed. The rules
  on this page still apply.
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

## Work sessions

- **Use a fresh context for each implementation step.** I clear the context after
  a step is handed over. Design work and discussions of findings stay in the same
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
