# Finishing a step

Used after every implementation or design step, and after planning or review
changes. In Claude Code: `/finish-step`.

## The checks

Run only the checks for what changed:

| Changed | Checks |
|---|---|
| Rust code | `cargo build --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` and the tests of the changed modules |
| The test support crate (`src/test_support`) | Also `cargo test --workspace`, because the library's tests use it |
| A `Cargo.toml` or `Cargo.lock` | `cargo build --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` |
| Documentation comments or the public interface | `cargo doc --workspace --no-deps`, without warnings, and the documentation tests of the changed crate |
| Commands or their help | Compare the changed commands with the [design](../../design/command-line-interface.md). |
| Pages in `doc/`, `CLAUDE.md` or skills | `mdbook build doc` and `python3 dev/scripts/check_links.py` |
| The scripts in `dev/scripts/` | Run the changed script. Check that it finds a problem that should be found. |
| The session start hook, `doc/SUMMARY.md`, any phase file or the step format | `node --test .claude/helpers/current-step.test.cjs` and `node .claude/helpers/current-step.cjs` |

Fix the failures that the step causes, and run the check again. If a fix needs a
decision, ask the user. Do not add fixes for existing problems to the step, unless
they belong to it. Report them, also if they are only warnings, and plan a fix if
needed.

**A failure blocks the tick, except in these cases:**

- **The check already failed before the step**, and the step adds no new
  failures. The step's *Done when* names the failure and the step that will fix
  it. Add this if it is missing. The other step must be in the same phase, before
  *All checks*. Add it if it does not exist yet. If it needs a decision, ask the
  user.
- **The step was planned to leave the check failing.** Its *Done when* already
  names the failure and the step that will fix it, which is also in the same
  phase. Do not add this afterwards for a failure that the step turns out to
  cause.
- **It is a [known failure](all-checks.md#known-failures)**, until step 3I4 is
  done. This does not have to be recorded in each step.

Compare the output with the output from before the step. If you cannot show that
a failure already existed, treat it as new. A check can stop at existing errors
and hide new ones. For Clippy, also compare the output of
`cargo clippy --workspace --all-targets` without `-D warnings`.

These failures are still reported as **FAILED**, never as passed. The cases do
not apply to a check that did not run, or whose tool is missing
([all checks](all-checks.md#the-checks)). Such a check never counts as passed.

## The tick

- Tick an implementation step when its *Done when* is met and its checks pass,
  except for the failures allowed [above](#the-checks). Tick a design step only
  after the user approves it. Remove any note about unfinished work.
- Update [What is implemented](../implemented.md) and
  [Known problems](../problems.md) if the step changes what they say.
- If the user asked for several steps at once, describe each one under *Steps* in
  [To review](../to_review.md): what it did, what to check, any decisions, and
  anything left undone. Always name tests that were changed or removed.

## The commit

1. **Check the branch.** If it is `main`, do not commit. Ask the user which
   branch to use.
2. **Format only the Rust files that the step changed**, with
   `rustfmt --edition 2021 <files>`. `rustfmt` also formats the modules that a
   file declares. Check `git status` afterwards. If it changed unrelated files,
   ask the user. Do not discard changes.
3. **Look at `git status` and the diff of each file.** Leave out changes that are
   not part of the step. If a file also contains someone else's changes, ask the
   user.
   A step taken up again from a stash also commits the stash's files (see
   [running a phase](implement.md#waiting-for-a-decision)).
4. **Add new files by path**, with `git add <files>`.
5. **Commit by path**, with `git commit -m "<message>" -- <files>`. For a longer
   message, write it to a file in `target/claude/implement/` or
   `target/claude/design/`. Then use `git commit -F <file> -- <files>`. Never
   use `git commit` without paths, because it includes everything that is staged.

Start the message with the step, such as `Step 2I1: make the tests safe`. For
other changes, use `Plan: …` or `Phase n: …`. Include any attribution lines that
the AI tool requires.

If `.git/index.lock` exists, try again later. Never remove it.

**Do not push.** The user does this.

## The handover

Say what changed and why, which checks ran and their results, and which did not
run. Name any refused commands and the next step. Then stop, unless the user
asked for several steps at once.
