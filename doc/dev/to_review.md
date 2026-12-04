# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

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
  *Decided in the review of 15I4:* the design's *The working directory*
  says that `-V`, `-prsc` and `-C` run in the first free `work/<n>/` of the
  build, and in a new empty directory outside a project. The empty
  `default/` directory is still to be fixed.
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
  *Run by the user in the review of 15I2:* the test in `tests/build.rs`
  fails with `executable bench in package matrix uses StdIO, which no
  package provides`, although `sac2c` finds `StdIO`. The cause is R15. The
  tests stay as they are; after R15's fix the user runs both again.
- **R14: Dependency updates.** `cargo update --dry-run --verbose` offers
  `cc` 1.12.0 → 1.13.0 (direct build dependency), `find-msvc-tools`
  0.1.16 → 0.1.17 (of `cc`) and `hashbrown` 0.17.1 → 0.17.2. The release
  notes of `cc` 1.13.0 (released 2026-12-04) list no breaking change and
  no MSRV change; it adds `Build::build_for_host`, inherits `RUSTFLAGS` only
  for Cargo's target, and fixes MSVC, nvcc and `CROSS_COMPILE` cases, none
  of which KnapSaC's preprocessor call uses. *Recommendation:* no step now;
  take them with the next routine `cargo update`.
- **R15: `TREE_OUTPUTDIR` is read as one directory, but it is a list.**
  `sac2c` prepends it to the tree path as text
  (`FMGRprependPath (PK_tree_path, global.config.tree_outputdir)` in
  sac2c's `options.c:542`, which writes `"%s:%s"`), so a value with `:`
  gives several directories. `sac2crc` files add to it with `+=`; on the
  user's machine `sac2c -t seq -C TREE_OUTPUTDIR` gives six directories,
  among them the standard library's `/home/niek/sac/Stdlib/build/lib`.
  `found_modules` (`src/sac2c/mod.rs:489`) takes the whole value as one
  path, which does not exist and is skipped, so no module of the standard
  library is found and every `use StdIO` fails with `NotProvided`.
  *Decided:* split `TREE_OUTPUTDIR` on `:` as `TREEPATH`, first in the
  search order; say so in *The search order* in
  `sac-compiler-integration.md`; a test with the stand-in gives it two
  directories. First among the fixes, because `knapsac build` does not work
  with such a setup.
- **R16: A failed call of `sac2c` is worded in two ways.** A failed scan
  says `` `…` failed with exit code 1 `` (`src/build/mod.rs:57`); a failed
  compile (`src/build/mod.rs:102`) and `Sac2cError::Failed`
  (`src/sac2c/mod.rs:89`) say `` `…` failed (exit status: 1) ``, Rust's text
  of an `ExitStatus`, also `(signal: 9 (SIGKILL))`. *Decided in the review
  of 15I10:* word every failed call as `` `…` failed with exit code <n> ``
  or `` `…` was killed by signal <n> (<NAME>) ``, with the names of
  `commands::run::exit_code`.
- **R17: The design's text for two decisions of the steps.** *Decided in the
  review of 15I7 and 15I4:* *The working directory* in
  `building-and-running.md` says "every call that compiles, also with
  `-M`" instead of "every call", because `sac2c -h <page>` runs in the
  current directory; and the build identity counts a tree by its path, size
  and time of change, not its name.
