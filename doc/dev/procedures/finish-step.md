# Finishing a step

Used after every implementation or design step, and after planning or review
changes. In Claude Code: `/finish-step`.

## The checks

Run only the checks for what changed:

| Changed | Checks |
|---|---|
| Rust code | `cargo build --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` |
| Rust code, **once step 2I1 allows tests** | The tests of the changed modules |
| Documentation comments or the public interface | `cargo doc --workspace --no-deps`, without warnings. **Once step 2I1 allows tests**, also the documentation tests of the changed crate |
| Commands or their help | Compare the changed commands with the [design](../../design/command-line-interface.md). Update `man.txt` only as the plan describes. |
| Pages in `doc/`, `CLAUDE.md` or skills | `mdbook build doc` and `python3 dev/scripts/check_links.py` |
| The scripts in `dev/scripts/` | Run the changed script. Check that it finds a problem that should be found. |
| The session start hook, `doc/SUMMARY.md` or the step format | `node --test .claude/helpers/current-step.test.cjs` and `node .claude/helpers/current-step.cjs` |

**Until step 2I1 allows tests, do not run `cargo test` in any form.** Say in the
handover that the tests were not run. See *Tests* in the
[work instructions](../claude.md#tests).

Fix a failing check and run it again. If the fix needs a decision, ask the user.
If existing code causes a warning, do not add unrelated fixes to the step.
Report the warning, and plan a fix if needed. Until step 3I4 is done, the
[known failures](all-checks.md#known-failures) do not block the tick.

## The tick

- Tick an implementation step when its *Done when* is met and its checks pass.
  Tick a design step only after the user approves it. Remove any note about
  unfinished work.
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
