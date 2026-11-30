# All checks

These checks cover the whole project. They run during the
[full review](full-review.md), and again at the phase's *All checks* item,
because the review's steps may have changed something. In Claude Code:
`/all-checks`.

## The checks

Run these one at a time. If one fails, still run the others.

| Check | Command |
|---|---|
| Formatting | `cargo fmt --all -- --check` |
| Clippy | `cargo clippy --workspace --all-targets -- -D warnings` |
| Build | `cargo build --workspace` |
| All tests, including documentation tests | `cargo test --workspace` (**only once step 2I1 allows tests**) |
| API documentation | `cargo doc --workspace --no-deps`, without warnings |
| Book | `mdbook build doc` |
| Links | Check the links and their `#section` parts in `doc/` and `CLAUDE.md`, and the paths in the skills. Step 1I6 adds a script for this. |
| Session start hook | `node --test .claude/helpers/current-step.test.cjs` |

**Until step 2I1 allows tests, skip `cargo test` in every form.** Report it as
**not run**, not as passed. See *Tests* in the
[work instructions](../claude.md#tests). Phase 1 can be completed without it.
Every later phase needs it to pass.

A check whose command or script is missing has also **not run**. It must never
count as passed.

## Results

Give one table with **passed**, **failed** or **not run** for each check, and
the reason for anything that was not run.

- **During the full review**, each failure is a finding. Do not fix it yet.
- **At the *All checks* item**, fix the failures. If a fix needs a decision, ask
  the user. Then run all checks again. Tick the item when all required checks
  pass, and commit as described in [finishing a step](finish-step.md#the-commit),
  with the message `Phase n: all checks`.
