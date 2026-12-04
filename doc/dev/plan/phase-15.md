# Phase 15: building and running

This phase builds dependencies in the central cache and projects in their own
directory, by calling `sac2c`. It has no design steps or design check, because
[phase 10](../done/phase-10.md) designs it. The steps are a starting point, which phase
10 revises. Phase 10 gave each step a *Done when*.

Most tests use a stand-in for `sac2c`: a small program that records each call
and its working directory, and writes the files that `sac2c` would write. Tests
that need the real `sac2c` are skipped with a clear message if it is not
installed.

- [x] 15I6: **The table of `sac2c`'s options** (10D9, 3D8; after 3I6, 12I4). Add
  `sac2c` as a Git submodule in `vendor/sac2c/`, pinned at the release that
  the [design](../../design/sac2c-options.md#the-table) names. Write `build.rs`,
  KnapSaC's own `getoptions.h` and `build/sac2c-options.rs` with the class of every
  option, as the design describes, and write the table with its version to
  `OUT_DIR`. *Done when:* the table has every option of `AnalyseCommandlineSac2c`
  in its order, with its kind, choices and flag characters, `-d` and `-#` are
  debug options, and tests of the functions of `build.rs` show that an option
  missing from `sac2c-options.rs`, an option there that the table lacks, and an
  unknown macro each fail with a message that names it, and `knapsac --version`
  prints the table's version of `sac2c`.
- [x] 15I7: **The command line and profiles** (10D9; after 15I6, 12I1). Split
  the words of `knapsac build`, `run` and `debug` into KnapSaC's own options,
  the targets, `sac2c`'s options, the command's argument and the program's
  arguments, as the [design](../../design/sac2c-options.md#the-command-line)
  describes: every word with one dash is first found in the table, and only
  then handled as `-t`, `-target`, `-h` or `-help`. Check `sac2c`'s options
  against the table and their class, with the classes *Output only* and
  *Never*.
  Make the paths of `-E` and `-cppI` absolute. Choose the profile of each
  library and executable, with `--profile` and `default`, and put its options
  before those on the command line. Print the help of `-h`, and run
  `sac2c -h <page>` for `-h <page>`. Warn once when the release of `sac2c -V`
  differs from the table's. *Done when:* tests show that options of both kinds
  may be mixed and keep their order, the prefix rules of `sac2c` (`-O3`,
  `-tseq`, `-DFOO`, an argument that starts with `-`), that `-trace a` is
  `-trace` and not target `race`, and `-tog` is `-tog` and not target `og`,
  each error of the design,
  an error for each refused class and its message, that `-install` is refused
  by every command, that `--debug` allows `-d`
  and `-#`, that relative paths are resolved against the current directory and
  against the project's directory for a profile, that a profile with `-t` is
  an error, that an unused profile is not checked, that profiles of
  dependencies are ignored, and the warning for another release but not for a
  development build of the same release.
- [x] 15I4: **The settings file and the build identity** (10D6, 10D9, 10D10, 10D21, 3D11; after
  14I4, 15I7). Read the settings file at the default location or from
  `KNAPSAC_SETTINGS`, which only the program reads, with `jobs` and `target`.
  Find the targets from `-t`, which `knapsac build` accepts several times, or
  else the settings or `default_sbi`, and check each target's name. Compute the build
  identity from the format, the target, the options of the profile and the
  command line in their order without those that only change the output,
  `sac2c -V`, the hash of
  `sac2c -t <target> -prsc`, and the trees that `sac2c` finds through
  `sac2crc`, which it lists through the read-only functions of 3I7. Run every
  call of `sac2c` with the code of 14I4, in a new empty directory with absolute
  paths, and refuse a project directory with the characters that the design
  forbids. *Done when:* tests show the defaults, a missing settings file, an
  unknown field, that `-t` takes precedence over the settings, that a changed
  `-prsc` output, option or tree gives another identity, also for a tree in a
  directory of `SAC_TREE_PATH` outside the test directory, but an output-only
  option such as `-v` and another path to the same `sac2c` do not, that each call runs in
  an empty directory that is removed afterwards, and that a project directory
  with a space is refused, and that a target name such as `../x`, `a/b` or
  one of 65 characters is refused, from `-t` and from the settings file.
  From 15I7: `knapsac::sac2c::command_line::split` gives the targets of `-t`
  as written, without checks or a count, and `release_warning` the warning
  for the output of `sac2c -V`, which this step prints once per command.
  `build_options` gives the options of a build, with the profile's first;
  `knapsac build`, `run` and `debug` end with a temporary error after the
  checks, which 15I2, 15I3 and 15I8 replace.
- [x] 15I5: **The module graph** (10D6, 10D18, 10D19, 10D20; after 15I4, 13I3). Find the modules
  that each file uses with `sac2c -t <target> <options> -M`, without the
  output-only options, starting at the
  project's modules and executables, and only for what is needed. Keep the
  results of a package in the cache in a scan entry, and those in `target/` with
  the fingerprints, by the hash of the file's contents. Record a failed `-M` in
  the scan entry with its exit code and output, and report it only when the
  module is used, but only when `sac2c` exits normally: a signal is an error at
  once, and makes no scan entry. Check that each module
  used is in the file's own package, in a direct dependency, or found through
  `sac2crc`, and report the design's errors for a module that is not declared, a
  module that no package provides, and a cycle between modules. A module is
  found by its name in the library of a package, which gives its file.
  *Done when:*
  tests show that a module in a subdirectory of the library, such as the
  design's `src/linalg/solve/Solve.sac`, is found by its name alone, that its
  fingerprint is `fingerprints/modules/<package>/<Module>.toml`, so that a
  dependency called `bin` with a module named like an executable does not
  clash, that an unused module of a dependency is not built, that a scan
  entry is reused, that an unchanged file is not scanned again, that `-v` is
  not passed to `-M`, that a failed `-M` of an unused module in a scan entry
  gives no error, and that of a used one the error with the recorded output,
  also in a later command without calling `sac2c`, that a `-M` stopped by a
  signal is an error at once and makes no scan entry, so that the next command
  calls `sac2c -M` again, that a failed `-M` in
  `target/` is an error at once, each error of
  the design, and that packages that depend on each other in a cycle without a
  cycle between their modules are accepted.
- [x] 15I1: **Building modules in the cache** (10D4, 10D6, 10D20; after 15I5). Decide
  for each module where it is built. Compute build keys, and build each missing
  module in its own build entry with the calls of the design, through `tmp/`,
  with `build.toml`. Pass every module that it uses, directly or indirectly,
  with `-T` and `-L`. Check that `sac2c` made the tree. Run up to `--jobs`
  calls at once, the default from the settings or 1, and start a module only
  when the modules that it uses are built. When a call fails, start no new
  calls, wait for the running ones, and print the failed call with its output.
  Record use in `.used` and `.compiled`. *Done when:* tests show the calls of
  the design's example for `Twiddle` and `Fft`, that an existing entry is
  reused and its `.compiled` and its source entry's `.used` are still set, that a failed build leaves no entry, no `tmp/<entry>` and no
  `tmp/<entry>.cwd`, that a leftover `tmp/<entry>.cwd` with a file in it is
  removed before the entry is built, that a
  file that declares another module is an error, that a module that uses a path
  dependency is not built in the cache, that with `--jobs 2` independent modules
  run at once and a module waits for those that it uses, that another target or
  option gives another entry, and that two processes that need the same module
  build it once.
  From 15I5: `knapsac::build::graph::module_graph` gives the checked graph
  from the roots, such as `project_units`, and keeps the `-M` result of a
  module in `target/` in its fingerprint's file with `identity`, `source` and
  `uses`; the fingerprint itself is still to be added to that file.
  The step is split into two parts, because the contents of `build.toml`, a
  format in the cache, need a decision:
  - [x] 15I10: **Building modules in the cache** (10D4, 10D6, 10D20; after
    15I5). Everything of 15I1 except the contents of `build.toml`. *Done
    when:* the tests of 15I1's *Done when* pass.
  - [x] 15I11: **`build.toml`** (10D4; after 15I10). Write `build.toml` in each
    build entry, with the inputs of its build key. *Done when:* a test shows
    the file of `Twiddle` and `Fft` in the design's example, and that the
    design describes its fields.
- [x] 15I2: **`knapsac build`** (10D6, 10D9, 10D10, 10D12, 10D21; after 15I1, 14I3). Build the
  modules of the project, of its path dependencies and of the packages that use
  them in `target/<target>/<profile>/modules/`, and the executables in
  `target/<target>/<profile>/bin/`, with fingerprints and the
  [project lock](../../design/building-and-running.md#the-project-lock), as the
  design describes. Make one build for each target and each profile that the
  library and executables get, which share `--jobs`. Print the lines of the
  design, with `sac2c`'s output other than errors only for the project and its
  path dependencies, and each call's output as one block. *Done when:* tests show the calls of the design's example, that a
  second build compiles nothing, that a change to `Utils.sac` compiles `Utils`,
  `Matrix`, `Solve` and `bench` and nothing in the cache, that a change to
  another file of a package, such as a header, compiles its modules again, that
  changing where a symbolic link among those files points compiles its modules
  again, but changing the file that it points to does not, that a FIFO among
  them is left out, that a leftover `.KnapSaC.lock.tmp` compiles nothing, that
  a file changed and changed back compiles nothing, that a failed module has no
  fingerprint and is compiled again, and that builds for two targets exist side
  by side, also from one command with `-t seq -t mt_pth`, whose calls share
  `--jobs` and stop together on a failure, that an executable with the profile
  `release` is built in `target/<target>/release/` and the library in
  `target/<target>/default/`, that a module needed by both with the same
  options is built once in the cache, that a file left in
  `target/<target>/<profile>/work/<n>/` is removed before `sac2c` runs there,
  and that switching between profiles compiles nothing, that `-v` is passed
  for modules in `target/` but not for those in the cache, and that adding it
  compiles nothing, that `--locked` fails instead of changing the lock file,
  and that a build with every locked version in the cache does not contact the
  remote, that two builds of one project run one after the other and the
  second waits with the design's message, that a build waits for
  `knapsac update` and the other way round, and that `knapsac cache clean`
  waits for a build and a build for it, without a deadlock. With the real
  `sac2c`, a test shows that the program uses the
  dependencies' modules and not other modules with the same name in the
  directory where KnapSaC is run.
  From 15I10: `knapsac::build::compile::locations` gives where each module of
  a graph is built, with the build key and entry of each module in the cache,
  `build_in_cache` builds those, and `indirect_uses` gives the modules for
  `-T` and `-L` in their order. `run_jobs`, visible only in `build`, runs jobs in the order
  of their dependencies, up to `--jobs` at once, and can take the modules in
  `target/` and the executables too, so that all builds share one limit;
  `Settings::jobs` gives the number. Nothing prints `Compiling` lines yet.
- [x] 15I3: **`knapsac run`** (10D6, 10D9, 10D12; after 15I2). Build only what one
  executable needs, with its profile unless `--profile` is given, and run it in
  the current directory with the arguments after `--`. Choose the executable by
  name, or the only one. Exit with the program's
  exit code, or `128 + n` with a message for a signal, as the
  [command-line page](../../design/command-line-interface.md#exit-codes)
  describes, and record use in `.ran`. Release `target/build.lock` and
  `cache.lock` after `.ran` is written and before the program starts.
  *Done when:* tests show that an unneeded
  executable is not built, the error that lists the names when there are
  several, the arguments, the exit code, a program killed by a signal, and
  that the executable's profile is used, that the program runs in the current
  directory when that is a subdirectory of the project, and that while the
  program runs, `knapsac build` of the project and `knapsac cache clean` do
  not wait for it; and with the real `sac2c`, that the
  program finds the module libraries of its dependencies in the cache and in
  `target/`.
  From 12I4: KnapSaC has no handler for Ctrl-C yet, so the signal stops it and
  a shell shows 130 with nothing printed. Waiting for the program needs a
  handler, which needs `libc` or a crate such as `ctrlc`; this step decides
  the dependency.
  From 15I2: `knapsac::commands::build::build` plans one build per target and
  profile from `project_units`, makes the graphs and locations, and builds
  with `build::compile::build_all`, which takes the roots of each build, so
  `run` can share the planning with only the executable as root. `main.rs`
  still ends `run` and `debug` in `prepare_build` with the temporary error.

- [x] 15I9: **`knapsac clean`** (10D8; after 15I2). Remove everything in the
  project's `target/` except `target/build.lock`, while holding that lock, as
  the [design](../../design/command-line-interface.md#knapsac-clean) describes.
  *Done when:* tests show that `target/` is emptied but `build.lock` stays, that
  the cache does not change, that `clean` waits for a build of the project, and
  that a project without `target/` succeeds.

- [x] 15I8: **`knapsac debug`** (10D9, 3D11, 10D12; after 15I3). Build what one unit uses,
  and make one call of `sac2c` on it in `target/<target>/<profile>/debug/<unit>/`,
  with `<unit>` as `<package>/<Module>` or `exec/<name>`,
  with every option of the table, as the
  [design](../../design/building-and-running.md#knapsac-debug) describes, and
  `--command-only`. Hold the
  [project lock](../../design/building-and-running.md#the-project-lock) and
  `cache.lock` until the call of `sac2c` ends. *Done when:* tests show the call for a module of the
  project, an executable, `<package>/<Module>` and `exec/<name>`, the error
  for a name that is both an executable and a module of the project, and that
  `exec/<name>` and `<package>/<Module>` then give the executable and the
  module, each in its own directory, that the options on the
  command line are not passed to the dependencies, that `-b` and `-d` are
  accepted and `-install` is refused, that KnapSaC passes no `-o` when one is given, that the directory
  is emptied before and kept after the call, that `--command-only` prints the
  call without running it, that nothing is recorded as built, that a build of
  the project waits until the call of `sac2c` ends, and that
  KnapSaC exits with `sac2c`'s exit code.
  From 15I3: `commands::build::build_units` builds the library with
  `Executables::All` or `Executables::One`, keeps both locks in `Built`, and
  gives the program and its build entries for `One`; `debug` can extend it
  with its own roots and `CommandKind::Debug`. `main.rs` still ends `debug`
  in `prepare_build` with the temporary error. The Ctrl-C handler of
  `knapsac run` is `keep_running_on_ctrl_c` in `commands::run`, and
  `Ran::exit` gives the exit code and message for a signal, which `debug`
  needs for `sac2c` too.

- [x] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] 15I12: **Fixes from the full review** (after 15I8, 15I9). The findings
  R1 to R8, R10 to R13 and R15 to R18 of the full review, in this order:
  - *R15:* split `TREE_OUTPUTDIR` on `:` as `TREEPATH`, first in the search
    order, and say so in *The search order* in `sac-compiler-integration.md`.
  - *R1:* `--verbose` prints every call of `sac2c` as `Running <command line>`,
    as `command-line-interface.md` says.
  - *R2:* remove `build_in_cache`, and let its tests in `compile_test.rs` call
    `build_all` with one build, with the same cases.
  - *R3:* remove the outdated "From …:" paragraphs under the ticked steps of
    this file.
  - *R4:* the test `a_build_waits_until_the_call_of_sac2c_ends` in
    `tests/debug.rs` checks the build's `Waiting for another KnapSaC process
    that uses this project` line, as `clean_test.rs` does.
  - *R5:* keep the check of debug options in a profile under `knapsac debug`,
    but word its message for `knapsac debug`: what the unit uses is built as
    `knapsac build` builds it, without `--debug`. Correct the sentence in
    `building-and-running.md` that says debug takes the other options of
    `knapsac run`, so that it leaves out `--debug`.
  - *R6:* reword *Options are passed as they were written* in
    `sac2c-options.md`: options are passed as written, the build key counts
    each option by its name and argument, so `-O3` and `-O 3` give the same
    key, and `build.toml` shows the form of the build that made the entry.
  - *R7:* `BuildError::NoTree` carries `sac2c`'s output, which is printed as
    for `CompileFailed`, in `target/` and in the cache.
  - *R8:* a unit in `target/` is up to date only if its fingerprint matches and
    its output (`bin/<name>` or the module's tree) exists. Say so under
    *In `target/`* in the design.
  - *R10:* turn off clap's `help` subcommand. Phase 17 designs a `knapsac help`
    command.
  - *R11:* `-V`, `-prsc` and `-C` run in the first free `work/<n>/` of the
    build, as *The working directory* says, so that no empty
    `target/<t>/default/` is left.
  - *R12:* `build.rs` describes `vendor/sac2c` only if
    `git -C vendor/sac2c rev-parse --show-toplevel` is that directory, and
    otherwise gives no description.
  - *R16:* word every failed call of `sac2c` as
    `` `…` failed with exit code <n> `` or
    `` `…` was killed by signal <n> (<NAME>) ``, with the names of
    `commands::run::exit_code`.
  - *R17:* in `building-and-running.md`, *The working directory* says "every
    call that compiles, also with `-M`" instead of "every call"; the build
    identity counts a tree by its path, size and time of change, not its name.
  - *R18:* the message ``the build has no package `<name>` `` of
    `knapsac debug` becomes ``the project uses no package `<name>` ``.
  - *R13:* after the step, the user runs the two tests with the real `sac2c`
    (in `tests/build.rs` and `tests/run.rs`) with a `sac2c` and its standard
    library in `PATH`. A failure becomes a step.
  *Done when:* tests show `TREE_OUTPUTDIR` with two directories, the
  `Running … -M …` and compile lines with `--verbose`, the reworded messages
  of R5, R16 and R18, `sac2c`'s output with a missing tree, a removed
  `bin/<name>` and a removed tree built again, that `knapsac help build` is
  refused, and that a build with only a non-default profile leaves no
  `target/<t>/default/`; the design pages say what R5, R6, R8, R15 and R17
  name; and `build_in_cache` and the outdated notes are gone. The tests of
  R13 are the user's, after the step, and are not needed for the tick.

- [ ] 15I13: **Refactoring from the full review** (after 15I12). Finding R9 of
  the full review: one helper for the arguments of a call of `sac2c`
  (`build_module`, `build_in_target`, `debug::arguments`), one `describe`
  (`sac2c/mod.rs`, `build/graph.rs`), one way to join standard output and
  error, a private `Sac2c::command()` that sets `SAC_TREE_PATH` and the rest
  of the environment, a helper in `main.rs` for the request of `build`, `run`
  and `debug`, `run_jobs` in its own module `build/jobs.rs`, the help out of
  `command_line.rs`, and `build_units` split into planning and building.
  *Done when:* the duplicates are gone, no file of `src/` that the step
  touches has more than about 600 lines, and the tests pass unchanged, except
  for moved unit tests.

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
