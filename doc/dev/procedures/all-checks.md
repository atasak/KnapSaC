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
| Links | `cargo run --quiet --manifest-path dev/link_check/Cargo.toml`: the links and their `#section` parts in `doc/`, `CLAUDE.md` and the skills, and the paths in backticks in `CLAUDE.md` and the skills. It reads Markdown as mdBook does. It reports links with a title, links in angle brackets and reference links as unsupported. Every page must be in `doc/SUMMARY.md`, and each procedure must have its own skill that names the correct page. The start of `dev/link_check/src/lib.rs` describes the exact rules |
| Session start hook | `node --test .claude/helpers/current-step.test.cjs` |
| Book | `mdbook build doc`, which also needs `mdbook-mermaid` (see [Building the docs](../docs.md#setup)) |
| Formatting | `cargo fmt -- --check` |
| Clippy | `cargo clippy --all-targets -- -D warnings` |
| Build | `cargo build` |
| API documentation | `cargo doc --no-deps`, without warnings |
| All tests, including documentation tests | `cargo test` |
| The tests with the real `sac2c` | `dev/scripts/with_sac2c.sh cargo test --no-fail-fast with_the_real_sac2c`, with `sac2c` and its standard library built from `vendor/` in `target/sac/` (see [Tests](../claude.md#tests)). `cargo test` skips these tests when no `sac2c` is in `PATH`. When these builds are missing, for example on the first run or after `cargo clean`, the script builds them first, which takes a long time. Until step 16I12 is done, `all_checks.py` uses the user's local builds instead |
| Minimum Rust version | `rustup run <toolchain> cargo test --locked --target-dir target/rust-version`, with a toolchain whose rustc has the `rust-version` from `Cargo.toml`: the toolchain named after that version, or else `stable`. A version without a patch number accepts any patch release, such as 1.100.1 for 1.100. Its own target directory keeps the other checks' files. Install the toolchain with `rustup toolchain install <version> --profile minimal` |
| The link check's formatting, Clippy and tests | The same commands as above, with `--manifest-path dev/link_check/Cargo.toml` after `fmt`, `clippy` or `test` |

**A missing tool is shown in one of two ways.** In both cases, the script exits
with an error:

- **not run**, with "could not start", if the script cannot start the command
  itself, for example because `mdbook`, `node` or `cargo` is missing. The
  minimum Rust version is also not run, with rustup's errors and the versions it
  found, if rustup has no toolchain whose rustc has the `rust-version`.
- **FAILED**, with an exit code, if the command starts but then cannot find
  something it needs. This can happen if Clippy or `rustfmt` is missing, because
  Cargo itself does start. The script only sees Cargo's exit code, so look for
  the cause in the check's log. Report that the tool is missing and that the
  check itself did not run.

A check that did not run, or whose tool is missing, never counts as passed.

## Results

Give the script's table, with the cause of each failure and the reason for
anything that was not run.

- **During the full review**, each failure is a finding. Do not fix it yet.
- **At the *All checks* item**, fix all failures, also if they did not block an
  earlier step. If a fix needs a decision, ask the user. Then run all checks
  again. Tick the item when all checks pass,
  and commit as described in [finishing a step](finish-step.md#the-commit),
  with the message `Phase n: all checks`.
