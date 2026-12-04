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

### 15I7: the command line and profiles

New module `knapsac::sac2c::command_line` (`src/sac2c/command_line.rs`):
`split` takes the words after `build`, `run` or `debug` apart (KnapSaC's own
words for clap, the targets, the options of `sac2c` as `GivenOption`, the
help), matching one-dash words against the table by `sac2c`'s prefix rules
and checking choices and flag characters; `check` checks the classes;
`choose_profile` and `build_options` choose a profile and put its options
first; `release_warning` reads `sac2c -V`; `help` lists the table by class.
`knapsac build`, `run` and `debug` are in the CLI: `main.rs` (`prepare`)
finds the command after the global options, gives the rest to `split`, and
hands clap only KnapSaC's own words. `-h`, `-help` and `--help` print clap's
help of the command plus the table; `-h <page>` runs `sac2c -h <page>`
(new `Sac2c::help`). Unknown and refused options exit with 2.

What to check: `src/sac2c/command_line.rs` against the design's *The command
line*, *Classes of options*, *Paths* and *Profiles*; the tests in
`src/sac2c/command_line_test.rs` and `tests/sac2c_options.rs`; the help
(`knapsac build -h`).

Decisions:

- **Please confirm:** `sac2c -h <page>` runs in the current directory, not in
  a new empty directory, because it only prints and compiles nothing, and
  `-h` works outside a project, where neither `target/` nor a cache entry
  gives a directory. The design's *The working directory* says "every call";
  if you agree, it could say "every call that compiles, also with `-M`".
- **Please confirm:** messages that the design does not give: a missing
  argument (`-O needs an argument`, also for `-t`, so that the next word
  cannot become the command's argument); a choice (`-mt_bind best: best is
  not a choice of -mt_bind` with the list); the classes Debug ("exists only in
  a debug build of sac2c, so knapsac build accepts it only with --debug"),
  Controlled by KnapSaC ("is controlled by KnapSaC") and Internal ("is
  internal to sac2c"), each with the hint to `knapsac debug`; `--profile`
  with a profile that the file lacks (`there is no [profile.fast] in
  KnapSaC.toml`, exit code 1); errors in a profile, prefixed with
  `[profile.release] in KnapSaC.toml: `, also for `-h` and `-help` (not only
  `-t` and `-target`) and for a word without a dash.
- Small: after the first help option, only words with two dashes are read, so
  that `knapsac build -h opt --sac2c <path>` works; words with one dash after
  it are not checked.
- Small: the design's example of an unknown option was `-Ofast`, which is
  `-O` with the argument `fast` (numbers are left to `sac2c`); it is `-fast`
  now.
- Small: the commands end with a temporary error after the checks (`knapsac
  build does not work yet: it comes in step 15I2`, and 15I3, 15I8), and the
  unused fields of their arguments have `#[expect(dead_code)]` naming those
  steps. 15I4 has a note about the targets and the release warning, which it
  prints after its call of `sac2c -V`.
- Small: `knapsac::Error::details` now returns `Vec<String>`, because the
  details of `OptionError` are formatted. `--jobs` is a `NonZeroUsize`.
- Small: `split` takes a function that says which of KnapSaC's own options
  take a value; `main.rs` answers it from clap's definitions, so the list is
  not written twice. A relative path of `-E` or `-cppI` uses the current
  directory found in `prepare`.
- Small: the joined argument of an option is cut from the word with
  `OsStr::from_encoded_bytes_unchecked` (one `unsafe`, after the ASCII name),
  so that non-UTF-8 paths stay as given.

## Review findings

Findings from the current design check or full review.

