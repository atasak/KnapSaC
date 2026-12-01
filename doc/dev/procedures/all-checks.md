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
| Links | `python3 dev/scripts/check_links.py`: the links and their `#section` parts in `doc/`, `CLAUDE.md` and the skills, and the paths in backticks in `CLAUDE.md` and the skills. It reports links with a title, links in angle brackets and reference links as unsupported. Every page must be in `doc/SUMMARY.md`, and each procedure must have its own skill that names the correct page. The start of the script describes the exact rules |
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

**A missing tool is shown in one of two ways.** In both cases, the script exits
with an error:

- **not run**, with "could not start", if the script cannot start the command
  itself, for example because `mdbook`, `node` or `cargo` is missing.
- **FAILED**, with an exit code, if the command starts but then cannot find
  something it needs. This can happen if Clippy or `rustfmt` is missing, because
  Cargo itself does start. The script only sees Cargo's exit code, so look for
  the cause in the check's log. Report that the tool is missing and that the
  check itself did not run.

A check that did not run, or whose tool is missing, never counts as passed. It
is also not a known failure.

## Known failures

Formatting, Clippy and API documentation fail because of Rust code from before
phase 1. Step 3I4 fixes this, because there is
[no coding in phases 1 and 2](../claude.md#steps-and-phases) unless the phase
needs it. **Until 3I4 is done:**

- These failures do not block a step, the *All checks* item or the wrap-up in
  phases 1 and 2. In phase 3, they do not block the steps before 3I4. Phase 3
  itself can only be completed without them.
- They are still reported as **FAILED**, never as passed.
- **New failures are not known failures**, also in these three checks. The rules
  for other failures, and how to compare the output, are in
  [finishing a step](finish-step.md#the-checks).

Step 3I4 removes this section and the references to it.

## Results

Give the script's table, with the cause of each failure and the reason for
anything that was not run.

- **During the full review**, each failure is a finding. Do not fix it yet.
- **At the *All checks* item**, fix all failures except the
  [known failures](#known-failures), also if they did not block an earlier step.
  If a fix needs a decision, ask the user. Then run all checks again. Tick the item when all other required checks pass,
  and commit as described in [finishing a step](finish-step.md#the-commit),
  with the message `Phase n: all checks`.
