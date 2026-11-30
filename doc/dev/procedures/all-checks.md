# All checks

These checks cover the whole project. They run during the
[full review](full-review.md), and again at the phase's *All checks* item,
because the review's steps may have changed something. In Claude Code:
`/all-checks`.

## The checks

**`python3 dev/scripts/all_checks.py`** runs these one at a time. If one fails,
it still runs the others. The output of each check goes to
`target/claude/all-checks/`.

| Check | Command |
|---|---|
| Links | `python3 dev/scripts/check_links.py`: the links and their `#section` parts in `doc/` and `CLAUDE.md`, and the links and paths in the skills |
| Session start hook | `node --test .claude/helpers/current-step.test.cjs` |
| Book | `mdbook build doc` |
| Formatting | `cargo fmt --all -- --check` |
| Clippy | `cargo clippy --workspace --all-targets -- -D warnings` |
| Build | `cargo build --workspace` |
| API documentation | `cargo doc --workspace --no-deps`, without warnings |
| All tests, including documentation tests | `cargo test --workspace` (**only once step 2I1 allows tests**) |

**Until step 2I1 allows tests, skip `cargo test` in every form.** The script
shows it as **not run**, not as passed. Only 2I1 may change `TESTS_ALLOWED` in
the script. See *Tests* in the [work instructions](../claude.md#tests). Phase 1
can be completed without the tests. Every later phase needs them to pass.

A check whose program is missing has also **not run**, and the script then
exits with an error. A check that did not run must never count as passed.

## Results

Give the script's table, with the cause of each failure and the reason for
anything that was not run.

- **During the full review**, each failure is a finding. Do not fix it yet.
- **At the *All checks* item**, fix the failures. If a fix needs a decision, ask
  the user. Then run all checks again. Tick the item when all required checks
  pass, and commit as described in [finishing a step](finish-step.md#the-commit),
  with the message `Phase n: all checks`.
