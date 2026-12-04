# To review

This page is for the user to review. Entries are removed once they have been
dealt with. See [Documentation](claude.md#documentation) in the work
instructions.

## Steps

### 15I12: Fixes from the full review

The findings R1 to R8, R10 to R12 and R15 to R18. All of the *Done when* is
met. R13 is yours: run the two tests with the real `sac2c`
(`with_the_real_sac2c_…` in `tests/build.rs` and `tests/run.rs`) with a `sac2c`
and its standard library in `PATH`; a failure becomes a step.

What changed:

- **R15:** `Sac2c::found_modules` splits `TREE_OUTPUTDIR` on `:`, first in the
  order. *The search order* in `sac-compiler-integration.md` says so, and so
  does the list in `versions-and-lock-file.md` (*A module that `sac2c` finds
  itself*).
- **R1:** `Sac2c::run`, `version`, `configuration`, `setting` and
  `found_modules` take the `Output` and print `Running <command line>` with
  `--verbose`, so `-V`, `-prsc`, `-C`, `-M` and every compile are printed.
- **R2:** `build_in_cache` is gone; its description moved into `build_all`'s.
  The tests in `compile_test.rs` call `build_all` with one build whose graph
  holds only the modules in the cache, so that nothing in `target/` is built
  and the tests stay the same.
- **R3:** the five "From …:" paragraphs of the phase file are gone.
- **R4:** `a_build_waits_until_the_call_of_sac2c_ends` (`tests/debug.rs`)
  writes the build's standard error to a file and waits for the `Waiting for
  another KnapSaC process that uses this project` line, instead of sleeping
  300 ms.
- **R5:** `build_options` with `CommandKind::Debug` checks the profile as
  `knapsac build` without `--debug` does, and turns a refused debug option
  into the new `OptionError::DebugInProfile`, with the message of the step and
  the hint ``To pass it only to the call on the unit, use `knapsac debug
  <unit> -d …`.``. `build_units` now passes `CommandKind::Debug` for
  `knapsac debug`. *`knapsac debug`* in `building-and-running.md` shows the
  error, and its last sentence says "except `--debug`".
- **R6:** *Options are passed as they were written* in `sac2c-options.md` is
  reworded as the step says.
- **R7:** `BuildError::NoTree` has `output`; its details are the output's
  lines and then the hint, in `target/` and in the cache. The output is not
  also printed as a block.
- **R8:** `build_all` skips a unit in `target/` only if its fingerprint
  matches and its output (the tree, or `bin/<name>`) exists. *In `target/`*
  says so.
- **R10:** `disable_help_subcommand` on `knapsac` and on `knapsac cache`.
- **R11:** `-V`, `-prsc` and `-C` run in `work/1/` of the command's first
  build. For `knapsac debug`, the unit's profile is now found before these
  calls, from the unit's name (the check of the name by `choose_unit` stays
  where it was). *The working directory* says where these calls run.
- **R12:** `build.rs` stops with an error if `git -C vendor/sac2c rev-parse
  --show-toplevel` is not `vendor/sac2c`; *The version* in `sac2c-options.md`
  says so.
- **R16:** the new `sac2c::ended` words a failed call as
  `` failed with exit code <n> `` or `` was killed by signal <n> (<NAME>) ``,
  with the names of `commands::run` (`signal_name` is now `pub(crate)`). It is
  used by `Sac2cError::Failed` and `BuildError::CompileFailed`; `ScanFailed`
  already had this form. *Output and failures* says so.
- **R17:** *The working directory* says "every call of `sac2c` that compiles";
  the build key's table says "path, size and time of change".
- **R18:** the message is ``the project uses no package `<name>` ``.

Decisions to check:

- **R1, `knapsac debug`:** `Sac2c::run_in` does not print the call, because
  `knapsac debug` already prints `Running <command line>` without `--verbose`;
  with `--verbose` it would appear twice.
- **R5:** under `knapsac debug`, the other refused classes in a profile, such
  as `-b`, keep the message of `knapsac build` (`… so knapsac build does not
  accept it`), with the hint to give it to `knapsac debug` on the command
  line. Only the debug options got the new message, as the step says.
- **R7:** the hint comes after `sac2c`'s output in the details.
- **R11:** I did not write in the design what happens outside a project (the
  review of 15I4 mentioned "a new empty directory outside a project"), because
  no command asks `sac2c` about itself outside a project yet.
- **R12:** "no description" became an error that stops the build, with the
  hint to run `git submodule update --init`, because the table needs the
  version and the release. I did not test it by building in a copy without
  `.git`.
- **Test stand-in:** `TestDir::sac2c` writes each `#compile-warning <text>`
  line of a compiled file to standard error, for the tests of R7.

Tests that were changed: `the_trees_of_tree_outputdir_sac_tree_path_and_treepath_are_found_in_search_order`
(two directories in `TREE_OUTPUTDIR`, so `Fft` is now found in the second),
`a_profile_is_checked_like_the_command_line` (`-b 3` in a profile under
`CommandKind::Debug` is now refused, where it was accepted before; plus the
`-d` case), `a_file_that_declares_another_module_is_an_error` (checks the
output), `a_failed_call_gives_its_output_and_still_removes_the_directory`,
`a_failed_sac2c_v_is_an_error`, the `-h x` test in `tests/sac2c_options.rs`
(new wording), the R18 message in `debug_test.rs`, and
`a_build_waits_until_the_call_of_sac2c_ends` (R4). The tests that called
`build_in_cache` now go through `build_all`. New tests:
`there_is_no_help_command`, `verbose_prints_every_call_of_sac2c`,
`the_calls_about_sac2c_itself_run_in_a_build_that_the_command_makes`,
`a_compile_killed_by_a_signal_names_the_signal`,
`a_module_that_makes_no_tree_gives_sac2c_s_output`,
`a_removed_executable_or_tree_is_built_again`,
`debug_of_an_executable_with_another_profile_leaves_no_default_directory` and
`a_debug_option_in_the_profile_is_refused_with_a_message_for_debug`.

### 15I13: Refactoring from the full review

Finding R9. No behaviour changes; all of the *Done when* is met.

What changed:

- **Arguments of a call:** the new crate-private builder
  `sac2c::arguments::Arguments` (`new(target)`, `options`, `output`, `uses`,
  then `file` or `scan` for `-M`). `build_module`, `build_in_target`,
  `debug::arguments` and the `-M` call of the scanner use it, each in its own
  order (`knapsac debug` puts `-T`/`-L` before the options, as the design
  says).
- **One `describe`:** `sac2c::describe`, now `pub(crate)` and generic over
  `AsRef<OsStr>`; the copy in `build/graph.rs` is gone. **Joining standard
  output and error:** `sac2c::written`, used by `standard_output`, the scan
  and both compiles.
- **`Sac2c::command()`:** private; sets the arguments, the directory and
  `SAC_TREE_PATH`, for `run`, `run_in` and `help`. `run` and `run_in` take
  `&[impl AsRef<OsStr>]`, so callers pass `Vec<OsString>` directly.
- **Compiling:** `build_module` and `build_in_target` share `compiling` (the
  `Compiling` line) and `compile` (the call, `CompileFailed`, `NoTree`).
  `build_module` takes the `Build` instead of its parts, so its
  `too_many_arguments` exception is gone; its `-T`/`-L` come from
  `call_inputs`, which drops the panic for a used module that is not in the
  cache (the use list for `build.toml` still panics on it).
- **`main.rs`:** `Building` (settings, targets, project, `sac2c`, cache,
  jobs) with `request()` replaces the three copies; `Context::sac2c` now
  returns the `Sac2c` with `SAC_TREE_PATH`.
- **`build_units`:** split into `plan` (checks, profiles, `sac2c` about
  itself, lock file, modules, one `Planned` per build) with `choose_profiles`,
  and the building itself.
- **`run_jobs`** and `lock` are in `build/jobs.rs`; the help is in
  `sac2c/help.rs`.

Decisions to check (to bring each touched file to about 600 lines):

- **New modules beyond the finding:** `sac2c::profile` (`ProfileChoice`,
  `choose_profile`, `build_options`, from `command_line`), `build::location`
  (`Location`, `CacheBuild`, `locations`, `indirect_uses` and their helpers,
  from `compile`), the private `sac2c/found.rs` (the `impl Sac2c` of
  `found_modules`; the types stay in `sac2c`, so their paths do not change),
  and the program's `src/main_context.rs` (`Context` and `Building`), which
  `conventions.md` now names under the layers. The fingerprint files'
  helpers (`fingerprint_path`, `fingerprint_text`, `stored_fingerprint`,
  `read_fingerprint`, `toml_names`, `names_of`) moved from `graph.rs` to
  `fingerprint.rs`.
- **Sizes now:** `compile.rs` 516, `sac2c/mod.rs` 616, `graph.rs` 622,
  `command_line.rs` 611, `main.rs` 611, `commands/build.rs` 442.

Tests: none changed in content. Moved: the profile tests from
`command_line_test.rs` to the new `profile_test.rs` (with copies of the
helpers they use), and `the_help_lists_the_options_of_sac2c_by_class` to
`help_test.rs`. Imports changed in `commands/build_test.rs` (`ProfileChoice`)
and `build/compile_test.rs` (`location`).

Flaky test, seen once: in one full `cargo test`,
`the_options_go_only_to_the_unit_s_call` (`tests/debug.rs:436`, `!call.contains("-b")`)
failed; it passed in ten runs after it, alone and in the full suite. I did
not keep its message. Probably not this step's (no behaviour changed), but
worth watching.

Refused command: see the step's report (`sed -i` in a compound command, not
needed; the edit was made with the Edit tool).

### 15I14: Fixes after 15I12

- **R12, decision:** by your decision, the error of 15I12 is kept: when
  `vendor/sac2c` is not its own Git repository, `build.rs` stops with an
  error instead of giving no description. `build.rs` did not change. *The
  version* in `sac2c-options.md` already says this, and was left as it is.
  The step's R12 point and *Done when* in `phase-15.md` were reworded to
  match.
- **R13:** `use Array: all;` added to `bench.sac` in
  `with_the_real_sac2c_the_program_finds_its_module_libraries_in_the_cache_and_in_target`
  in `tests/run.rs` (changed test), since `+` on `int` needs `Array`.
- **What to check:** the reworded step, and the test with the real `sac2c`
  if you want to run it again.

## Review findings

Findings from the current design check or full review.
