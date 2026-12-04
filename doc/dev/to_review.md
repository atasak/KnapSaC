# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

### 15I6: the table of `sac2c`'s options

`sac2c` v2.1.0-PuurGeluk is the submodule `vendor/sac2c/` (added by the user).
`build.rs` cuts `AnalyseCommandlineSac2c` out of `options.c`, runs the
preprocessor on it through `cc` (new build dependency, named by the design) with
`build/getoptions.h`, twice for `DBUG_OFF`, checks the classes in
`build/sac2c-options.rs`, and writes `sac2c_options.rs` to `OUT_DIR`. The table
is `knapsac::sac2c::options` (`TABLE`, `VERSION`, `RELEASE`). `knapsac
--version` prints `knapsac 0.1.0 (options of sac2c 2.1.0)`.

What to check: the classes in `build/sac2c-options.rs` against the design's
table; the generated table (`target/debug/build/knapsac/*/out/sac2c_options.rs`);
`build/table_test.rs` and `src/sac2c/options_test.rs`.

Decisions:

- **The user's decision:** the classes are not a RON file with a hand-written
  parser, but `build/sac2c-options.rs`, one Rust expression, a list of
  `(name, Class)` pairs, which `build.rs` takes in with `include!`. Cargo reruns
  `build.rs` when it changes. The design's *The classes* and the step's text
  say so now.
- Small: the files are in `build/` (`getoptions.h`, `sac2c-options.rs`,
  `table.rs` with the text functions, `table_test.rs`). The library takes in
  `build/table.rs` only for tests, as the private module `build_table`, with
  `#[allow(dead_code)]` because only `build.rs` uses all of it. Written in the
  conventions under *The crate*.
- Small: `src/sac2c.rs` and `src/sac2c_test.rs` moved to `src/sac2c/mod.rs` and
  `src/sac2c/sac2c_test.rs`, so that the table is the submodule
  `sac2c::options`, as the conventions' directory form asks.
- Small: names `Sac2cOption`, `OptionKind` (`Flag`, `Argument`,
  `OptionalArgument`, `Fixed`), `OptionValues` (`Any`, `Choices`, `Flags`) and
  `OptionClass` (`Allowed`, `OutputOnly`, `Debug`, `ControlledByKnapsac`,
  `Never`, `StopsBuild`, `Internal`, `NoEffect`). `-t`, `-target`, `-h` and
  `-help` have the class `Allowed`, because KnapSaC reads them before the class
  matters.
- Small: an unknown macro is an identifier `ARGS_X…` or `ARG_X…` (capitals) left
  in the preprocessor's output. `build/getoptions.h` defines every macro of
  sac2c's `getoptions.h`.
- Small: `-printfunsets` has two flag masks; `sac2c` checks each character
  against both, so the table keeps the characters of every mask.
- Small: `build.rs` also fails on an option twice in the source or in the list,
  and on records out of place; it reruns when the submodule's `HEAD` moves.
- Small: `knapsac --version` gets the release through
  `cargo::rustc-env=KNAPSAC_SAC2C_RELEASE`, because clap needs the text when
  it is compiled; the test `version_prints_knapsac_s_version_on_standard_output`
  was renamed and now expects the release too.
- Small: the design's example message for `-check x` listed the flag `s`, which
  v2.1.0 does not have; it now lists a, c, p, g, b, t, m, e, h and d.
- `src/sac2c/options_test.rs` checks the release `2.1.0` literally, so a new
  submodule release also changes that test.

## Review findings

Findings from the current design check or full review.

