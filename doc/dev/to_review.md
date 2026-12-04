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

### 15I4: the settings file and the build identity

New module `knapsac::settings` (`src/settings.rs`): `Settings` with `jobs`
and `target`, `Settings::read` (a missing file gives the defaults) and
`parse`, with errors that name the file, line and field, as for
`KnapSaC.toml`; `location` (`KNAPSAC_SETTINGS`, which must be absolute) and
`default_location` (XDG on Linux, `Application Support` on macOS). New area
`knapsac::build` (`src/build/mod.rs`): `BuildIdentity::new` from the target,
the options, the output of `sac2c -V`, that of `-prsc` (as its SHA-256) and
the trees of `found_modules`; `inputs()` writes them in a fixed order with
lengths, `hash()` gives the 16 digits for a scan entry; `FORMAT` is `1`;
`check_project_dir` refuses whitespace and the cache's forbidden characters
(shared through the new `cache::forbidden_character`). `Sac2c` gets
`version` and `configuration` (`-V` and `-t <target> -prsc`, in an empty
directory, through a shared `standard_output`), and `Target::default_sbi`.
`command_line` gets `check_targets` (names, each once, at most one for `run`
and `debug`) and `choose_targets` (`-t`, else the settings, else
`default_sbi`). The program now checks `-t` with the other options (exit 2),
then reads the settings, checks the project's directory, finds `sac2c`, takes
the project lock, reads the project, chooses the library's profile, runs
`sac2c -V` in `target/<first target>/<profile>/work/1/`, prints the release
warning once, and ends with the temporary error as before.

What to check: `src/settings.rs`, `src/build/mod.rs` against *Build keys*,
*Paths* and *The settings file* in `building-and-running.md`; the tests in
`src/settings_test.rs`, `src/build/build_test.rs`,
`src/sac2c/command_line_test.rs` and `tests/build.rs`.

Decisions:

- **Please confirm:** messages that the design does not give: `knapsac run
  takes one target, but -t is given 2 times` with the hint `To build several
  targets at once, use knapsac build.` (exit 2); `the project's directory
  '…' contains the character ' ', which sac2c cannot pass to the linker` with
  `Move the project to a directory without it.`; `KNAPSAC_SETTINGS is …, which
  is not an absolute path`; the problems of the settings file (`it is not a
  field of the settings file`, `it must be a whole number greater than 0, not
  0`, the target's own message).
- **Please confirm:** the target of the settings file is checked when the file
  is read, so an invalid `target` is an error also when `-t` is given. An
  invalid `-t` is a wrong command line (exit 2), checked before anything runs;
  an invalid settings file is exit 1.
- **Please confirm:** the program takes the project lock and runs `sac2c -V`
  in `target/<first target>/<library's profile>/work/1/` already now, so that
  it can print the warning that 15I7 left to this step. The design names no
  directory for the questions to `sac2c` about itself. 15I2 replaces this with
  the full builds.
- Small: a tree in the identity is its full path, size and time of change (in
  nanoseconds since 1970); the design says "name". An option is its name and
  its argument, so `-O3` and `-O 3` give the same identity. A target given
  twice with `-t` counts once. Without a home directory and `XDG_CONFIG_HOME`,
  there is no settings file, which means the defaults.
- Small: `jobs` in the settings must be greater than 0, as `--jobs`. The field
  list has a comment that phase 16 adds the timeouts.
- Small: the conventions' list of layers names `build` and puts `settings`
  between the areas and `commands`; `manifest::toml_reading` is now
  `pub(crate)`, because `settings` uses it.
- Small: the stand-in `TestDir::sac2c` answers `-V` and `-t <target> -prsc`
  with the files `sac2c-version` and `sac2c-prsc` of the test directory.
- Changed test: `the_debug_option_allows_d_and_hash` in
  `tests/sac2c_options.rs` now gives the commands a project and a stand-in
  for `sac2c`, because they read both before the temporary end.
- `SettingsProblem::Target` boxes its `Sac2cError`, so that `knapsac::Error`
  stays under Clippy's limit for large errors.

### 15I5: the module graph

New module `knapsac::build::graph` (`src/build/graph.rs`): `module_graph`
takes `GraphInputs` (the project, the lock file, the `BuildPackage`s of
`check_modules`, the found modules, the build identity with its options, and
`target/<target>/<profile>/`), the roots, `sac2c` and the cache, and gives a
`ModuleGraph`: every needed module (`ModuleId`, package and module) and
executable with the modules that it uses directly (`Used::Module` or
`Used::Found` for a module that `sac2c` finds itself). `Unit` is a module or
an executable; `project_units` gives those of `knapsac build`. It goes
breadth-first from the roots, so only what is needed is scanned. A package
from the index or Git is scanned at once into its scan entry
(`scan/<package-key>/<commit>/<identity>.toml`, through `make_entry` with
`tmp/<entry>.cwd` as the working directory); a failed `-M` is recorded there
and becomes `BuildError::ScanFailed` only when the module is used, a signal is
`Sac2cError::Failed` at once and leaves no entry. The project, path
dependencies and executables are scanned in `work/1/` and their result kept in
`fingerprints/modules/<package>/<Module>.toml` or `fingerprints/bin/<name>.toml`.
Then each use is checked (`NotDeclared`, `NotProvided`), and the graph for a
cycle (`Cycle`), with the design's messages. `BuildError` gets these variants
and `InvalidScanEntry`, `Sac2c`, `Cache` and `FileAccess`. Nothing calls it
yet: 15I1 and 15I2 do.

What to check: `src/build/graph.rs` against *The module graph* and
*Fingerprints* in `building-and-running.md`; the tests in
`src/build/graph_test.rs`; the stand-in in `src/testing/mod.rs`.

Decisions:

- **Please confirm:** the `-M` result in `target/` is reused only when both
  the file's contents and the build identity are unchanged. The design said
  only the contents, but the result depends on the options (`-D`), and the
  options on the command line have no directory of their own. The design's
  *Fingerprints* section now says so.
- **Please confirm:** the formats, now in the design: a scan entry has a table
  per module, `[Fft]` with `uses = [...]`, or `exit-code` and `output`; the
  file next to a fingerprint has `identity` (the 16 digits that name a scan
  entry), `source` (the SHA-256 of the file) and `uses`. The field of the
  fingerprint itself is left to 15I2. A file in `target/` that cannot be read
  is scanned again; an invalid scan entry is an error (`the scan entry … is
  not valid: …`, with `Remove the file, so that the package is scanned
  again.`).
- **Please confirm:** messages that the design does not give: `module Plot in
  package fft cannot be scanned: \`sac2c -t seq -M …\` failed with exit code 1`
  with the output below it, and for an executable, `executable bench in
  package matrix uses …`. The lock's activity is `scans fft a4e17c3b…`.
- Small: a use is looked up in this order: the file's own package, its direct
  dependencies (from the lock file), the modules that `sac2c` finds
  (`FoundModules::find`, without case), and then the other packages, for the
  error. Package modules are compared exactly. A line of `-M` that is not a
  valid module name after `lib` and before `Tree<variant><ext>` is left out.
  A cycle is reported from the lowest module on.
- Small: `FoundModules` gets `tree_suffix` (`Tree<variant><ext>`), which
  `found_modules` already read; `resolution::choice::shortest_chains` is now
  `pub(crate)`, for the chain in `NotDeclared`.
- Small: the stand-in `TestDir::sac2c` answers `-M <file>` from the file's
  `use` and `import` lines, fails with exit code 1 on `#error` and kills
  itself on `#signal`, and logs each call's arguments in `sac2c-calls.log`.

### 15I10: building modules in the cache (part of 15I1)

15I1 is split: 15I10 is everything but the contents of `build.toml`, and
15I11 (`build.toml`) waits for its format, with the question and options under
its checkbox in the phase file. New module `knapsac::build::compile`
(`src/build/compile.rs`): `locations` decides for each module of the graph
whether it is built in the cache (`Location::Cache` with `CacheBuild`: build
key, entry and its path) or in `target/`, from the lock file, dependencies
first; `build_in_cache` builds the missing entries through `make_entry`, with
`sac2c -t <target> <options without output-only> -o tmp/<entry> -T/-L … <file>`
in `tmp/<entry>.cwd`, checks the tree
`<out>/tree/<TARGET_ENV>/<SBI>/lib<M>Tree<variant><ext>`, and records
`.compiled` and the source entry's `.used`; `indirect_uses` gives the `-T`/`-L`
modules sorted by name; `run_jobs` runs up to `--jobs` jobs in threads, a node
after its dependencies, and on a failure starts nothing new, waits, and returns
the first error. `BuildIdentity::build_key` gives the key; `Settings::jobs`
gives `--jobs`, else the settings, else 1.

What to check: `src/build/compile.rs` against *Where a module is built*,
*Build keys*, *The working directory*, *One call per module*, *In parallel*
and *Output and failures* in `building-and-running.md`; the tests in
`src/build/compile_test.rs`, the new tests in `src/build/build_test.rs` and
`src/settings_test.rs`; the stand-in in `src/testing/mod.rs`.

Decisions:

- **Please confirm:** splitting 15I1 so that its only big decision, the fields
  of `build.toml`, waits in 15I11. Until then, a build entry holds no
  `build.toml`; the doc comment of `build_in_cache` names 15I11.
- **Please confirm:** messages that the design does not give: `module Twiddle
  in package fft cannot be compiled: \`sac2c -t seq -o … …/Twiddle.sac\`
  failed (exit status: 1)` with `sac2c`'s output below it; `sac2c did not make
  the tree of module Twiddle from \`…/Twiddle.sac\`` with `Check that the file
  declares the module with the name of the file.` The lock's activity is
  `compiles Twiddle of fft a4e17c3b…`.
- Small: the build key is written as the identity's inputs are (lengths before
  texts, counts before lists), in the order of the design's table: format,
  package key, commit, directory, module, the rest of the identity, then the
  count and the keys of the modules used directly, in the order of their
  package and name. `BuildIdentity::inputs` and `hash` give the same bytes as
  before.
- Small: `FoundModules` gets `tree_dir` (`tree/<TARGET_ENV>/<SBI>`), which
  `found_modules` already read, for the check of the tree.
- Small: the `.used` of each source entry is set before the modules are
  built, and `.compiled` after each entry is made or found. Nothing prints
  `Compiling` lines yet: 15I2 prints the design's lines, with the target and
  profile.
- Small: `graph::describe` is now `pub(super)`, for the failed call.
- Small: the stand-in `TestDir::sac2c` compiles a call with `-o`: it writes an
  empty tree and module library for `module <X>`, or an empty program, fails
  on `#compile-error`, waits for the seconds in `sac2c-delay`, and logs
  `start`/`end` in `sac2c-compiles.log`.
- Two processes are tested as two threads with their own `Cache`, whose entry
  locks exclude each other as two processes do.

### 15I11: `build.toml` (part of 15I1, which is now ticked)

With your decision (a). The design's *In the cache* in
`building-and-running.md` now lists the fields of `build.toml` with an
example for `Fft` (its own commit, ff9d22e, plus a fix of the example's
`sac2c-version` in the step's commit). `build_in_cache` writes the file in
`tmp/<entry>` after the check of the tree, from the new private
`BuildIdentity::build_toml`: `format`, `package-key`, `commit`, `dir`,
`module`, `target`, `options`, `sac2c-version`, `configuration`, a
`[[tree]]` per tree, and `[uses]`. 20D2 adds no input to the build key, so
nothing else is in it; `format` is `FORMAT`, still `1` in the code until
phase 20 makes it `2`.

What to check: the design's new text and example; `build_toml` and
`utc_time` in `src/build/mod.rs`; the tests
`a_build_entry_holds_build_toml_with_the_inputs_of_its_build_key` in
`src/build/compile_test.rs` and
`times_of_change_are_written_in_utc_with_a_fraction_only_if_there_is_one` in
`src/build/build_test.rs`.

Decisions:

- Small: `modified` is a TOML date-time (RFC 3339, unquoted), such as
  `2026-12-03T23:59:59.25Z`, with the fraction of a second only if there is
  one, trailing zeros removed, because the build key counts nanoseconds.
- Small: each option is written as `sac2c` gets it, its words joined by a
  space (`"-O 3"`, `"-checkc"`). `-O3` and `-O 3` give the same key, so the
  file shows the form of the build that made the entry.
- Small: strings are written by `toml_edit`, as in scan entries, so the
  output of `sac2c -V`, which ends in a newline, is a multi-line string
  (`"""`). The design's example shows that form.
- Small: `[uses]` lists the modules in the order of the build key (package,
  then name); a path that is not UTF-8 is written with replacement
  characters.
- Small: the date calculation of `format_date` moved to the new
  `cache::manage::civil_date`, which `format_date` and `utc_time` share;
  `hex` and `toml_string` moved from `graph.rs` to `build/mod.rs`, for both.

### 15I2: `knapsac build`

`knapsac build` builds now. New `knapsac::commands::build` (`build` with a
`BuildRequest`): it checks the project's directory, takes the project lock,
reads the project, chooses the profile of the library and of each executable,
runs `sac2c -V` (with the release warning), opens the cache, checks the lock
file (`lock_versions`, with `--locked`), finds the modules, and per target
asks `-prsc` and the found modules and checks them; then it plans one build
per target and profile that the library or an executable gets, makes each
build's module graph and locations, and hands them all to the new
`build::compile::build_all`. That runs one job graph for all builds with one
`--jobs` limit: a module in the cache once per build entry (as
`build_in_cache`), and each module or executable in `target/` whose
fingerprint changed, in `target/<target>/<profile>/modules/<package>/<Module>/`
or `bin/<name>`, with every option (also `-v`), `-T`/`-L` of the cache entries
and `target/` directories, in `work/<n>/` (`n` from 1 to `--jobs`, a free slot
per running call). It prints `Compiling <name> (<package>)`, with ` [<target>]`
or ` [<target>, <profile>]` when there are several builds, the output of each
call in `target/` as one block (new `Output::block`), and a `Finished` line per
build. New `build::fingerprint`: `other_files` hashes the other files of a
package (links by their target, FIFOs left out), `fingerprints` gives each
unit's fingerprint from the identity, the file, the other files and the
fingerprints or build keys of the modules it uses. New `file_access::read_link`.
`main.rs` calls the library for `build`; `run` and `debug` keep their temporary
end.

What to check: `src/commands/build.rs`, `build_all` and `build_in_target` in
`src/build/compile.rs`, and `src/build/fingerprint.rs` against *Several builds
in one command*, *In `target/`*, *Fingerprints*, *One call per module*, *In
parallel* and *Output and failures* in `building-and-running.md`; the tests in
`src/commands/build_test.rs`, and in `tests/build.rs`.

Decisions:

- Small (left to this step by 15I5): the fingerprint is the field
  `fingerprint`, first in `fingerprints/…/<unit>.toml`, before `identity`,
  `source` and `uses`. Before a call the file is written without it, so the
  `-M` result stays and a failed unit has no fingerprint.
- **Please confirm:** the `Finished` line names the profile whenever there is
  one, also with a single build (`Finished target seq, profile release in
  0.3s`); the design's examples only show it with several builds. The time is
  from the start of the command to the end of the build's last call.
- **Please confirm:** the `Compiling` line of a package from Git on a branch
  or `rev` shows only its name (`Compiling Fft (fft)`), and that of an
  absolute path dependency `(utils, /home/me/utils)`, like `../utils`. A module
  in the cache that several builds need is labelled with the first build.
- **Please confirm:** the output of a call in `target/` is printed also with
  `--quiet`, because it may hold `sac2c`'s warnings.
- Small: the fingerprint's inputs are written like the identity's (lengths
  before texts): the identity's inputs, the file's SHA-256, the SHA-256 of the
  other files, and per module used directly its package, name and fingerprint
  or build key. Other files count with a kind byte, their path and the SHA-256
  of their contents, or a link's target; `target`, `.git`, `KnapSaC.toml`,
  `KnapSaC.lock` and `.KnapSaC.lock.tmp` are left out only at the top of the
  package.
- Small: a unit in `target/` that is up to date is not a job at all; a stale
  unit that uses it does not wait for it. With one job, the order is the
  modules in the cache first, then the units of each build by package and
  name, then the executables.
- Small: `knapsac build` without a library builds only the executables'
  profiles; a project with neither builds nothing.
- Changed tests: `tests/build.rs` and `the_debug_option_allows_d_and_hash` in
  `tests/sac2c_options.rs` now give the project a module and the stand-in its
  settings, and expect `knapsac build` to succeed instead of its temporary end.
- Not run: the test with the installed `sac2c`
  (`with_the_real_sac2c_a_program_uses_its_dependencies_modules_not_those_where_knapsac_runs`
  in `tests/build.rs`) is skipped here, because no `sac2c` is in `PATH`. It
  builds a decoy `Utils` into the project's directory and checks that `bench`
  prints the dependency's value.
- Lock tests run as threads with their own locks, as in 15I10.

### 15I3: `knapsac run`

`knapsac run` builds and runs now. `commands::build::build` became a wrapper
of the new `build_units`, which takes `Executables::All` (build) or
`Executables::One(name)` (run): for `One` it chooses the executable right
after reading the project (new `commands::run::choose_executable`), plans the
library's build with its profile and the executable's build with its own (or
`--profile`), so other executables are not scanned or built, checks the
options as those of `run`, and returns `Built` with both locks still held and
the `Program` (its path in `bin/` and the build entries it uses, from
`indirect_uses`). New `commands::run::run` (`RunRequest`): records `.ran` for
those entries, drops the cache (`cache.lock`) and then the project lock, sets
a Ctrl-C handler that does nothing, and runs the program in the current
directory with the arguments after `--` and KnapSaC's standard streams.
`Ran::exit` gives the exit code: the program's, or `128 + n` with
`<name> was killed by signal <n> (<NAME>)`, and 130 without a message for
`SIGINT`. New `RunError` in `knapsac::Error`. `main.rs` calls it; only `debug`
keeps the temporary end in `prepare_build`.

What to check: `src/commands/run.rs`, `build_units` in
`src/commands/build.rs`, and `run_program` in `src/main.rs` against
*`knapsac run`*, *The project lock* and *Only what is needed* in
`building-and-running.md` and *Exit codes* in `command-line-interface.md`;
the tests in `tests/run.rs` and `src/commands/run_test.rs`.

Decisions:

- Small (left to this step by 12I4): the dependency is `libc`, only on Unix,
  recorded in the conventions with `ctrlc` as not chosen. It gives the names
  of signals, whose numbers differ between systems, and `sigaction` for a
  handler that does nothing: a handler, unlike `SIG_IGN`, is reset in the
  program, so Ctrl-C still stops the program. The handler is set only once
  the locks are released; during the build Ctrl-C stops KnapSaC as before.
- **Please confirm** the error messages, which the design does not word:
  `the project has several executables, so `knapsac run` needs the name of
  one` and `the project has no executable `plot``, each with `Its executables
  are: bench, solve` (or `The project has no executables.`), and `the project
  has no executable to run` without executables. All are code 1, and come
  before any call of `sac2c`.
- Small: `knapsac run` builds the whole library too, with the library's
  profile, as *Only what is needed* lists it, so it may make two builds (as
  `knapsac build` would for that executable's profile).
- Small: a program stopped by `SIGINT` from elsewhere also gives 130 without
  a message, as KnapSaC cannot tell it from Ctrl-C. A signal without a name in
  the table is printed without the name. An exit code above 255 cannot occur
  on Unix; without a code KnapSaC exits with 1.
- Small: no `Running` line is printed for the program, as the design names
  none; `--verbose` prints only calls of `git` and `sac2c`.
- Test helper: the stand-in `sac2c` now writes a program as a shell script
  (`#!/bin/sh` plus the lines starting `#program `) and makes it executable,
  instead of an empty file.
- Changed tests: in `tests/build.rs`,
  `the_settings_give_the_target_and_t_takes_precedence` checks the target with
  `knapsac debug` instead of `run`, which now needs an executable; in
  `tests/sac2c_options.rs`, `the_debug_option_allows_d_and_hash` gives the
  project an executable and expects `knapsac run --debug -d nocleanup` to
  succeed.
- Not run: the test with the installed `sac2c`
  (`with_the_real_sac2c_the_program_finds_its_module_libraries_in_the_cache_and_in_target`
  in `tests/run.rs`) is skipped here, because no `sac2c` is in `PATH`.

### 15I9: `knapsac clean`

New `knapsac::commands::clean::clean`: if the project has a `target/`, it
takes the project lock (so it waits for a build of the project, with the
`Waiting` line), and removes every entry of `target/` except `build.lock`,
without following symbolic links; then it prints
`Removed <n> files, <size>` (size as in `knapsac cache`, through
`commands::cache::format_size`) and returns `Removed { files, bytes }`. The
cache is not opened. `main.rs` has the command `clean`, between `debug` and
`cache`, with no options of its own.

What to check: `src/commands/clean.rs` against *`knapsac clean`* in
`command-line-interface.md`; the tests in `src/commands/clean_test.rs` and
`tests/clean.rs`.

Decisions:

- Small: without `target/` it checks for it first and does not take the
  project lock, because the lock would create `target/`; it then prints
  `Removed 0 files, 0 B`, as the design says that it prints what it removed.
- Small: directories are not counted as files; a symbolic link counts as a
  file, with the size of the link itself. A `target/` without `build.lock`
  gets one from the lock and keeps it.
- Small: the help line is `Remove the project's target/, except
  target/build.lock`.

### 15I8: `knapsac debug`

New `knapsac::commands::debug`: `UnitName` (parsed by `clap`:
`<package>/<Module>`, `exec/<name>`, or a bare name), `choose_unit`,
`DebugError` (in `knapsac::Error`) and `debug` (`DebugRequest`, `Debugged`).
`build_units` takes `Roots` instead of `Executables` (`All`, `One`, and new
`Debug(name)`): for `Debug` it chooses the unit after the module check, plans
one build with only that unit as root, its profile (`--profile`, else the
executable's, else none) and without the command line's options, and returns
a `DebugUnit` with the unit's file, the `-T`/`-L` directories and the
profile's options. `build::compile::Build` has a new `skip`: that unit is
neither built nor given a fingerprint or build entry; new `call_inputs` gives
a unit's file and its `-T`/`-L` directories, now shared with
`build_in_target`. `debug` empties
`target/<target>/<profile>/debug/<package>/<Module>/` or `debug/exec/<name>/`,
and calls `sac2c -t <target> -T … -L … <profile's options> <command line's
options> [-o <out>] <file>` there with the new `Sac2c::run_in` (KnapSaC's
standard streams), holding both locks until it ends, with the Ctrl-C handler
of `knapsac run`. The exit code comes from the new `commands::run::exit_code`,
which `Ran::exit` now also uses. New `output::shell_words` writes the command
line. `main.rs` calls it in `debug_unit`; `prepare_build` and the temporary
end are gone.

What to check: `src/commands/debug.rs`, the `Roots::Debug` parts of
`build_units` in `src/commands/build.rs`, `skip` and `call_inputs` in
`src/build/compile.rs`, and `debug_unit` in `src/main.rs`, against
*`knapsac debug`* in `building-and-running.md` and *Exit codes* in
`command-line-interface.md`; the tests in `tests/debug.rs` and
`src/commands/debug_test.rs`.

Decisions:

- Small: the call prints `Directory <dir>` and `Running <command line>` as
  status lines. `--command-only` prints `cd <dir>` and the command line on
  standard output, quoted as a shell reads them, and leaves the directory
  empty.
- Small: the profile is checked as by `knapsac build` (`CommandKind::Build`);
  the command line's options are checked as those of `debug` by `main.rs`.
- Small: the paths of `-o` and `-olib` on the command line are checked with
  the restricted file access, relative to the call's directory.
- **Please confirm** the error messages, which the design words only for a
  name that is both: ``the project has no executable or module `<name>` ``
  (with the lists of executables and modules),
  ``the project has no executable `<name>` ``,
  ``the build has no package `<name>` ``,
  ``package `<p>` has no module `<M>` `` (with its modules), and without a
  unit ``the project has no executable, so `knapsac debug` needs the name of
  a module`` or ``… has several executables, so `knapsac debug` needs the
  name of a module or executable``. An invalid name is a wrong command line
  (code 2), from `clap`.
- Small: the scan of the unit (`sac2c -M`) still keeps its result in the
  unit's file under `fingerprints/`, as for any unit, but without a
  fingerprint, so nothing is recorded as built.
- Test helper: the stand-in `sac2c` has the markers `#compile-wait <path>`,
  `#compile-signal <name>` and `#compile-exit <code>` for a compiling call.
- Changed tests: in `tests/build.rs`, the two tests that ended at the
  temporary error now call `knapsac debug Matrix` and expect it to succeed
  (`assert_temporary_end` became `assert_debugged`); in
  `tests/sac2c_options.rs`, `the_debug_option_allows_d_and_hash` expects
  `knapsac debug -d nocleanup -b 3` to succeed and pass both options.
- Not done: the C files, libraries and build script objects of the design
  (`-Xp -I`, `-E`) are not passed, as they do not exist in the code yet; they
  come with phase 20.

## Review findings

Findings from the current design check or full review.

### Full review of phase 15

Read at fcfda45. All checks passed (12 of 12), but the two tests with the
real `sac2c` were skipped (R13). Line numbers are those at fcfda45.

- **R1: `--verbose` prints no call of `sac2c` except `-h`.**
  `command-line-interface.md` says `--verbose` prints every call of `git` and
  `sac2c` as `Running <command line>`. `Sac2c::run` (`src/sac2c/mod.rs:253`)
  and `run_in` take no `Output`, so `-V`, `-prsc`, the `-C` calls, every `-M`
  (`graph.rs:523`) and every compile (`compile.rs:515`, `615`) are silent;
  only `Sac2c::help` (`mod.rs:324`) calls `output.running`. Check:
  `knapsac --verbose build` shows `git` calls and `Compiling` lines but no
  `sac2c` command line. `run` dates from 14I4, but phase 15 sends every call
  through it, and no test covers `--verbose` for `sac2c`.
  *Recommendation:* give `Sac2c` the `Output` (or pass it to `run` and
  `run_in`) and print each call; add a test in `tests/build.rs` that expects
  the `Running … -M …` and compile lines.
- **R2: `build_in_cache` is used only by tests.** `pub fn build_in_cache`
  (`src/build/compile.rs:151`) has its only caller in `compile_test.rs:214`.
  The program uses `build_all` (`compile.rs:250`), which makes its own graph
  of cache jobs (`compile.rs:277-293`). So the 15I10 tests of `--jobs`, of a
  module that waits for what it uses, and of a failure test a scheduling path
  that the program never runs; `build_module` is shared, so the entries are
  covered. Check: `grep -rn build_in_cache src`.
  *Recommendation:* remove `build_in_cache` and let the tests call
  `build_all` with one build, with the same tests. Alternative: make it a
  thin wrapper of `build_all`.
- **R3: The "From …:" notes in the phase file are outdated.** In
  `doc/dev/plan/phase-15.md`, under ticked steps: 15I4 says `build`, `run`
  and `debug` end with a temporary error; 15I1 says the fingerprint is still
  to be added; 15I2 says nothing prints `Compiling` lines yet; 15I3 says
  there is no Ctrl-C handler yet and `main.rs` ends `run` and `debug` with
  the temporary error; 15I8 says `main.rs` ends `debug` with it. None of it
  is true any more, and the finished phases keep no such notes. Check:
  `grep -n "From 1" doc/dev/plan/phase-15.md`.
  *Recommendation:* remove these paragraphs in the step with the review's
  fixes, before the wrap-up.
- **R4: The debug lock test can pass when nothing waits.**
  `a_build_waits_until_the_call_of_sac2c_ends` (`tests/debug.rs:467-485`)
  starts `knapsac build` while debug's `sac2c` waits, sleeps 300 ms and
  checks that the build has not ended, with its output to `Stdio::null`. A
  build that does not wait but takes longer than 300 ms also passes.
  `clean_test.rs:86-121` checks the `Waiting for another KnapSaC process
  that uses this project` line instead.
  *Recommendation:* capture the build's standard error and check that line.
- **R5: `knapsac debug` refuses `-d` in a profile with a message about
  `knapsac build` and `--debug`.** `commands/build.rs:170` checks the
  profiles of `Roots::Debug` as `CommandKind::Build`, and `main.rs:506`
  passes `debug: false`. With `[profile.dbg] sac2c = ["-d", "nocleanup"]`
  and an executable with `profile = "dbg"`, `knapsac debug bench` fails
  with `-d exists only in a debug build of sac2c, so knapsac build accepts
  it only with --debug`, and the hint to use `knapsac debug <unit> -d …`,
  which the user is already doing; `knapsac debug` has no `--debug`
  (exit 2). Also, `building-and-running.md:1073` says debug's other options
  are those of `knapsac run`, which has `--debug`.
  *Recommendation:* (a) keep the check, but word the message for
  `knapsac debug` (what the unit uses is built as `knapsac build` builds
  it, without `--debug`), and fix the sentence about the other options to
  leave out `--debug`. Alternative: (b) allow debug options of a profile
  under `knapsac debug`, which builds the dependencies with them.
- **R6: The design says the build key follows the written form of an
  option; the code does not.** `sac2c-options.md` (*Options are passed as
  they were written*): "`-O3` stays `-O3` … so the build key follows what
  was given". `BuildIdentity::new` (`src/build/mod.rs:250-259`) keeps
  `(name, argument)`, so `-O3` and `-O 3` give the same key. This was a small
  decision of 15I4 and is sound, but the design sentence was not changed.
  *Recommendation:* reword it: options are passed as written, and the build
  key counts each option by its name and argument, so `-O3` and `-O 3` give
  the same key; `build.toml` shows the form of the build that made the
  entry.
- **R7: `sac2c`'s output is lost when it makes no tree.** In
  `build_in_target` (`src/build/compile.rs:516-540`) the output (`said`) is
  printed only after the tree check; the `NoTree` error drops it.
  `build_module` (`compile.rs:626-636`) does the same in the cache. With a
  file that declares another module, the user sees only `sac2c did not make
  the tree of module X` and the hint, without `sac2c`'s own messages.
  *Recommendation:* add the output to `BuildError::NoTree` and print it as
  `CompileFailed` does.
- **R8: A removed output in `target/` is not built again.** `build_all`
  skips a unit when its stored fingerprint matches (`compile.rs:296-299`),
  without checking that `bin/<name>` or the module's tree exists. After
  `rm target/default_sbi/default/bin/bench`, `knapsac build` compiles
  nothing and `knapsac run bench` fails with `cannot run …/bin/bench` until
  `knapsac clean`.
  *Recommendation:* a unit is up to date only if its output also exists.
  Alternative: accept it and say so under *In `target/`* in the design.
- **R9: Duplicate code and large files.** The `sac2c` arguments
  (`-t … -o … -T/-L … <file>`) are built three times: `build_module`
  (`compile.rs:594-613`), `build_in_target` (`compile.rs:500-513`) and
  `debug::arguments` (`debug.rs:353-389`). `describe` exists twice
  (`sac2c/mod.rs:554`, `build/graph.rs:557`); joining standard output and
  error four times; the `SAC_TREE_PATH` block three times in `sac2c/mod.rs`;
  `main.rs:414-523` repeats the settings, targets, project, `Sac2c` and
  `BuildRequest` lines for `build`, `run` and `debug`; `build_units`
  (`commands/build.rs:149-329`) mixes the `All`, `One` and `Debug` cases.
  Large files: `compile.rs` 790, `command_line.rs` 789, `main.rs` 746,
  `graph.rs` 708 and `sac2c/mod.rs` 693 lines.
  *Recommendation:* one helper for the arguments of a call, one `describe`,
  a private `Sac2c::command()` that sets the environment, a helper for the
  request in `main.rs`, `run_jobs` in its own module `build/jobs.rs`, the
  help out of `command_line.rs`, and `build_units` split into planning and
  building, in one step. Alternative: put it in unplanned work.
- **R10: `knapsac help build` differs from `knapsac build -h`.** Clap's
  `help` subcommand is on (`main.rs` has no `disable_help_subcommand`), so
  `knapsac help build` prints clap's help without the targets and the table
  of `sac2c`'s options that *Help* in `sac2c-options.md` describes.
  *Recommendation:* disable the `help` subcommand, as the design names only
  `-h`. Alternative: send `help build|run|debug` to the same help.
- **R11: Where `knapsac build` asks `sac2c -V`, `-prsc` and `-C`.** They
  run in `target/<first target>/<library profile>/work/1`
  (`commands/build.rs:185`), which is `default` without a library, so a
  project whose only build has another profile is left with an empty
  `target/<t>/default/work/`. This belongs to the open "Please confirm" of
  15I4. *Recommendation:* decide it with 15I4, then write in the design
  where these calls run, and remove the empty directory.
- **R12: `build.rs` describes the wrong repository without `vendor/sac2c/.git`.**
  `build.rs:65-68` runs `git -C vendor/sac2c describe --tags`. In sources
  without the submodule's `.git`, Git searches upwards and describes an
  outer repository. *Recommendation:* low priority; check first that
  `git -C vendor/sac2c rev-parse --show-toplevel` is `vendor/sac2c`, or put
  it in unplanned work.
- **R13: The tests with the real `sac2c` have never run.**
  `with_the_real_sac2c_a_program_uses_its_dependencies_modules_not_those_where_knapsac_runs`
  (`tests/build.rs`) and
  `with_the_real_sac2c_the_program_finds_its_module_libraries_in_the_cache_and_in_target`
  (`tests/run.rs`) skip, as no `sac2c` is in `PATH`, also in this review.
  A local build exists (`/home/niek/sac/sac2c/build_p/sac2c_p`), but no
  standard library found through `sac2crc` was set up for it.
  *Recommendation:* the user runs them once with a `sac2c` and standard
  library in `PATH` before the wrap-up; a failure becomes a step.
- **R14: Dependency updates.** `cargo update --dry-run --verbose` offers
  `cc` 1.12.0 → 1.13.0 (direct build dependency), `find-msvc-tools`
  0.1.16 → 0.1.17 (of `cc`) and `hashbrown` 0.17.1 → 0.17.2. The release
  notes of `cc` 1.13.0 (released 2026-12-04) list no breaking change and
  no MSRV change; it adds `Build::build_for_host`, inherits `RUSTFLAGS` only
  for Cargo's target, and fixes MSVC, nvcc and `CROSS_COMPILE` cases, none
  of which KnapSaC's preprocessor call uses. *Recommendation:* no step now;
  take them with the next routine `cargo update`.

