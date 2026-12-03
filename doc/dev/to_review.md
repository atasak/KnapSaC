# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

Open points of phase 12's steps. Their small decisions were approved.

- **12I4, exit code 130:** KnapSaC installs no handler for Ctrl-C, so the
  signal stops it, which a shell shows as 130 with nothing printed. Waiting for
  the program while it runs (`knapsac run`, 15I3) needs a handler, which needs
  `libc` or a crate such as `ctrlc`, a dependency for that step to decide.
- **12I5, `toml_edit` 0.25.21:** `Cargo.toml` asks for 0.25.21, and
  `Cargo.lock` also moves `toml_parser` from 1.1.5 to 1.1.7, where the fix is.
  The overflow: in 1.1.5, an array inside an inline table where a key belongs,
  as in `v = {[] a = [1]}`, closes once more in the recursion guard than it
  opens. Every such line raises the limit of 80 by one, so a deep array after
  many of them recurses until the stack overflows. A scratch program showed it
  with 0.25.15: 1000 such lines and a 1000-deep array abort a thread with a
  2 MB stack; with 0.25.21 even 100000 give the error. New tests
  `deep_nesting_after_invalid_inline_tables_is_an_error` in
  `configuration_test.rs` and `lock_file_test.rs` use 10000 lines and expect a
  syntax error on line 1. Check: the tests, and that the input is the right one
  (`ignore_to_value_close` in `toml_parser`'s `parser/document.rs`). 1.1.7 also
  limits the depth of dotted keys, which `toml_edit` already limited.
  `toml_edit` 0.25.21 and `toml_parser` 1.1.7 both have `rust-version = "1.85"`;
  no 1.85 toolchain is installed, so the build was not tried with it.

## Review findings

Findings from the current design check or full review.
