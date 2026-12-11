# Phase 22: the standard library and the integration tests as packages

This phase turns [SacBase/Stdlib](https://github.com/SacBase/Stdlib) and
[SacBase/IntegrationTests](https://github.com/SacBase/IntegrationTests) into
KnapSaC packages. It has two aims: to find out whether the package
configuration can describe real SaC projects, and to use the two packages as
integration tests that show that KnapSaC works as intended. It comes after
[phase 16](../done/phase-16.md), because the standard library compiles C code and
generates files, which needs C files and build scripts.

What is known about the two repositories now: Stdlib is built with CMake, for
each target in `TARGETS` (`seq`, `seq_checks` and `mt_pth` by default), in its
own build tree. Its modules are in `src/auxiliary`, `numerical`, `random`,
`stdio`, `structures`, `system` and `utrace`, split into core and extension
modules by `cmake/sac-core-ext.txt`. About 130 C files are compiled with
`sac2c -Xp -I… -cc ccrmod`, with a `-DHAVE_CONFIG_H` that is left over:
`cmake/config.cmake` no longer generates a `config.h`. Each `.xsac` file is
only copied to a `.sac` file before it is compiled, `stdio/src/FibreIO` has a
Flex and a Bison file, and
CUDA targets add `bench.cu`. IntegrationTests has eight programs in `src/`,
built by a `Makefile` with `-maxwlur 9 -maxwlmp 1`, as `seq`, with
`-check p` and with `-t mt_pth`. `test.sh` runs them with the arguments of the
`SEQ`, `CHECK` and `MT` lines at the top of each program, and checks neither
their output nor their exit codes.

**Where the packages live.** Both packages are in a branch `knapsac` of their
upstream repository, checked out in the submodules `vendor/stdlib` and
`vendor/integrationtests`. How commits and pushes are made there is in
[*Submodules*](../claude.md#submodules) in the work instructions.
IntegrationTests is the project, so it may depend on a branch:

```toml
[dependencies]
stdlib = { git = "https://github.com/SacBase/Stdlib.git", branch = "knapsac" }
```

Once both branches are merged, this becomes a `version`, as soon as Stdlib tags
a release with a `KnapSaC.toml`; its current tags have none, so KnapSaC skips
them with a warning. Once Stdlib is in the package index, the `git` URL goes.
A test with the packages needs no network: it fetches the commit checked out
in `vendor/stdlib` as branch `knapsac` into a bare repository in its test
directory, and in its clone of IntegrationTests replaces the URL above with
that repository, as *Submodules* says. A test branch that KnapSaC would prefer without `real-directories`
was considered and dropped: other users could not use it.

**The standard library's package.** The standard library is one package,
`stdlib`, without executables:

```toml
[package]
name = "stdlib"
cpp-include = "include"
build = "knapsac-build-c.sh"

[library]
dirs = "src"

[features]
default = ["ext"]
ext = ["EXT_STDLIB"]
fulltypes = ["FULLTYPES"]
```

- **One package, not a core and an extension package.** KnapSaC builds only
  the modules that something uses (see
  [only what is needed](../../design/building-and-running.md#only-what-is-needed)),
  so a project that uses no extension module never builds one. Two packages
  would depend on each other, core through `Array → ArrayTransformApl` and
  extension through `ArrayTransformApl → ArrayBasics`, and each release would
  have to keep their versions in step.
- **All 60 SaC files in `src/` are modules**, the ones that
  `cmake/sac-core-ext.txt` lists, so `dirs = "src"` takes in exactly these.
  The 15 `.xsac` files, which CMake only copies to a `.sac` name before it
  compiles them, are renamed to `.sac`, and so are their lines in
  `sac-core-ext.txt`.
- **`EXT_STDLIB` and `FULLTYPES` become
  [features](../../design/configuration-file.md#features)** of the package,
  which a project that depends on it chooses. `EXT_STDLIB` only adds imports to the modules that re-export others:
  `ArrayTransformApl` to `Array`, `Color8`, `Complex` and `Quaternion` to
  `Structures`, `ComplexMath` to `Numerical`, and `ComplexIO` and `FibreIO`
  to `StdIO`. The extension modules exist without it too. CMake turns it on
  by default (`BUILD_EXT`), so `ext` is a default feature: without it, a
  program that uses an APL function through `Array` would stop compiling.
  `FULLTYPES` adds `byte`, `short`, `longlong`, `ubyte`, `ushort` and
  `ulonglong` to the types of the macros in `include/builtin.mac` and
  `templates.mac`, with conversions to them, their bounds in `Constants`, and
  reading and printing them in `FibreIO`. CMake leaves it off by default,
  because every type multiplies the generated code, so `fulltypes` is not a
  default feature. The source keeps its macro names. No C file uses either
  macro, so the C files need neither.
- **`cpp-include = "include"`** gives the modules the
  [preprocessor include directory](../../design/configuration-file.md#preprocessor-include-directories)
  with `builtin.mac`, `templates.mac` and the other macro files, which CMake
  gives with `-cppI`. The `#include` lines stay as they are.
- **The CMake build keeps working on the branch.** 16I12 builds the standard
  library from `vendor/stdlib` with CMake, for the other tests with the real
  `sac2c`, and upstream can only merge a branch that does not break the build
  that its users have. `KnapSaC.toml` and the build script are added next to
  it. Whether CMake goes later is for upstream to decide.
- **The tests with the package use a `sac2c` that finds no installed
  standard library.** Otherwise every module of the package is also found
  through `sac2crc`, which is an
  [error](../../design/versions-and-lock-file.md#a-module-that-sac2c-finds-itself).
  `dev/scripts/with_sac2c.sh` also writes a second `sac2crc`, without the
  standard library, with a second wrapper directory, whose path it exports in
  `KNAPSAC_SAC2C_WITHOUT_STDLIB`. Its wrapper sets `SAC2CRC` to the second
  file in its own text, also when `KNAPSAC_STDLIB_BUILD` names another build:
  the first `SAC2CRC`, which the script exports, would otherwise reach it
  through the environment. A test with the package puts that directory
  first in the `PATH` of KnapSaC, and is skipped when the variable is not set.
  This is a stopgap: [phase 21](phase-21.md) decides what KnapSaC does when an
  installed module and a package's module are the same library, after which
  the second `sac2crc` may go.
- **The test of 22I1,** `with_the_real_sac2c_builds_the_standard_library` in
  `tests/build.rs`, builds the package as the project. Its setup clones
  `vendor/stdlib` into its `TestDir`, as
  [*Submodules*](../claude.md#submodules) says, and runs `knapsac build`
  three times in the clone's root: without options, with
  `--features fulltypes`, and with `--no-default-features`. So every module
  is built, and `cpp-include` is used in `target/`. Each build is for `seq`
  and has `--jobs 4`, because the default of one job would make the test
  needlessly slow. CUDA is left out until the decision in *22D4* in
  `to_review.md`.
- **The two tests with the standard library never run at the same time,**
  because `sac2c` uses a lot of memory: this one is in `tests/build.rs`, the
  one of *Running the integration tests* in `tests/run.rs`, and `cargo test`
  runs the test files one after another. Each file has only threads of its
  own in parallel. No lock is needed.

**The C code and the build script.** KnapSaC compiles the standard
library's C files itself, as [C files](../../design/building-and-running.md#c-files)
says, with nothing in the package for them, and a build script makes the
three objects that have no C file next to their SaC file.

- **`ccmod` instead of CMake's `ccrmod` changes nothing.** Outside CUDA both
  get `%cppflags% %compileflags%`; `ccmod` only preprocesses into a `.i`
  first. Every C file that a `linkobj` names compiles with
  `sac2c -t seq -Xp -I<its directory> -cc ccmod`. CMake's `-noprelude` does
  nothing with `-cc`, because `sac2c` returns before it loads the prelude.
- **Its flags are not needed.** No C file uses `HAVE_CONFIG_H`, `EXT_STDLIB`
  or `FULLTYPES`, and none needs the `-I include` of CMake's
  `SAC2C_EXTRA_INC`. Every header that a C file includes is next to it,
  apart from `sac2c`'s `sac.h` and `sacinterface.h` and the generated
  `FibreScan.tab.h`, and no two have the same name, also not one of
  `sac2c`'s. Every `#pragma header` of the package's own headers is
  commented out; the only one left is `<math.h>`. There is no `linkwith`.
- **CMake's `-Wno-…` flags** are not used (see *Targets and options*).
  `sac2c`'s C flags for the runtime contain `-Werror`, so a
  warning in a C file fails the build, but with GCC every C file and the
  generated code compile without these flags. `wordsize.c` does not compile
  with `-Wstrict-prototypes`, but no SaC file links it, so neither CMake nor
  KnapSaC compiles it.
- **The build script, `knapsac-build-c.sh`**, does only the C work that a C
  file next to the SaC file cannot do, not the build of the SaC modules.
  Flex and Bison make the C of `lex.FibreScan.o` and `FibreScan.tab.o` of
  `FibreIO`, and on the backend `Cuda`, `nvcc` makes
  `src/CudaBenchmarking/bench.o` from `bench.cu`:

  ```sh
  #!/bin/sh
  # Makes the objects of the standard library that KnapSaC cannot compile from
  # a C file next to the SaC file. "$@" is <sac2c> -t <target> <options>.
  set -e
  for tool in flex bison; do
      command -v "$tool" >/dev/null ||
          { echo "the standard library needs $tool to build FibreIO" >&2; exit 1; }
  done
  fibre="$KNAPSAC_PACKAGE_DIR/src/stdio/src/FibreIO"
  bison --defines=FibreScan.tab.h -o FibreScan.tab.c "$fibre/FibreScan.y"
  flex -PFibreScan -o lex.FibreScan.c "$fibre/FibreScan.l"
  mkdir -p "$KNAPSAC_OUT_DIR/src/FibreIO"
  for c in FibreScan.tab lex.FibreScan; do
      "$@" -Xp "-I$fibre" -Xp "-I$PWD" -cc ccmod -o "$PWD/$c.o" "$c.c"
      mv "$c.o" "$KNAPSAC_OUT_DIR/src/FibreIO/"
  done
  # The Scan*.c files of FibreIO, which KnapSaC compiles, include it.
  cp FibreScan.tab.h "$KNAPSAC_OUT_DIR/"

  if [ "$("$@" -CBACKEND)" = Cuda ]; then
      mkdir -p "$KNAPSAC_OUT_DIR/src/CudaBenchmarking"
      "$@" -cc ccmod -o "$PWD/bench.o" \
          "$KNAPSAC_PACKAGE_DIR/src/auxiliary/src/CudaBenchmarking/bench.cu"
      mv bench.o "$KNAPSAC_OUT_DIR/src/CudaBenchmarking/"
  fi
  ```

  The objects go to `<out>/<path>.o` with the path of the `linkobj`, where
  KnapSaC [finds them](../../design/building-and-running.md#what-a-build-script-makes).
  `FibreScan.tab.h` directly in the output makes it an include directory of
  the package's modules, so the C files of `FibreIO` get it. The generated C
  and the `.i` files stay in the working directory.
- **The generated C is not checked in**, so that `FibreScan.y` and
  `FibreScan.l` stay the only source, as in the CMake build. The package
  needs `flex` and `bison`, as CMake does.
- **The CUDA object follows the backend, not the target's name.** The SaC
  code chooses it with `#ifdef SAC_BACKEND_CUDA`, which only the backend
  `Cuda` defines. CMake matches the names `^cuda.*` and `multi_gpu`, which
  misses `sac2c`'s targets `MBair_cuda` and `MBpro_cuda` and a user's own
  target, whose modules then link an object that was not made, and builds it
  for nothing for `cudahybrid`, whose backend `CudaHybrid` links the C99
  `bench.o`.
- **A script for `sh`, not CMake.** The existing CMake build makes every
  module for every target in `TARGETS`, runs `sac2c -M` on all modules when
  it is configured, has no target for the objects alone, and does not take
  the target and options of KnapSaC's command. A script of its own for
  `cmake -P` works without a change to KnapSaC, because
  `#!/usr/bin/cmake -P` passes the command on in `CMAKE_ARGV3` and after, but
  would only add CMake as a requirement. It becomes worth it if the package
  needs CMake's checks of which `-Wno-…` flags the C compiler takes.

**Targets and options.** Every module of a build gets the project's options,
and the profiles of dependencies are ignored (see
[options for `sac2c`](../../design/sac2c-options.md)), so the standard library
gives no options to its own modules. It needs none.

- **The standard library has no targets of its own.** It is built for the
  target of the project's build. CMake's `TARGETS` (`seq`, `seq_checks` and
  `mt_pth`) only choose which variants are installed. Its only parts that
  depend on the target are the `#ifdef SAC_BACKEND_CUDA` of `Benchmarking`
  and the build script's `bench.o`; `MTClock`'s C file is compiled for every
  target. The test of 22I1 builds it for `seq`; IntegrationTests builds it
  for `seq`, `seq` with `-check p`, and `mt_pth`.
- **CMake's `-maxoptcyc 2 -linksetsize 500` are dropped.** Both only make
  the build faster: `-maxoptcyc` limits the optimisation cycles (`sac2c`'s
  default is 10), and `-linksetsize` is the number of functions in each
  generated C file (default 10). Without them the standard library builds
  more slowly. A project can put them in its profile, but then they apply to
  its own modules too. Options for the modules of one dependency are in
  [unplanned work](../unplanned-work.md#later-features).
- **No warning flags of `-Xc`.** CMake gives its checked `-Wno-…` flags only
  to the generated C of the modules and to the Flex and Bison objects; its C
  files get none. With GCC everything compiles without them (see *The C code
  and the build script*). Most of them are for clang on macOS, which is not
  tested here. That gap and its workaround are in
  [unplanned work](../unplanned-work.md#later-features).
- **IntegrationTests has one profile, on all eight executables:**

  ```toml
  [profile.tests]
  sac2c = ["-maxwlur", "9", "-maxwlmp", "1"]

  [[executable]]
  name = "fft"
  main = "src/fft.sac"
  profile = "tests"
  ```

  and the same for the other seven. The two options only tune, but they
  stay, because they are what the test suite tests. The three variants of
  the `Makefile` are `-t seq`, `-t seq -check p` and `-t mt_pth` on the
  command line. `-check p` is not a second profile, and not the target
  `seq_checks`, which is `seq` with `-check p` in another installed variant.
  The test builds no `-check p` variant of `fft`, `fmg` and `nbody`, which
  have no `CHECK` line (see *Running the integration tests*).
- **The standard library gets the programs' options too.** The `Makefile`
  links every variant with the installed standard library, built with
  CMake's options and, for `-check p`, without checks. With KnapSaC, its
  modules are built with `-maxwlur 9 -maxwlmp 1`, and with `-check p` in that
  variant, so their code is checked too. So each of the three variants builds
  the modules it needs once, each with its own build key.

**Running the integration tests.** One test with the real `sac2c`,
`with_the_real_sac2c_runs_the_integration_tests` in `tests/run.rs`, builds
and runs the programs of IntegrationTests with `knapsac run`, as `test.sh`
does with the `Makefile`'s programs.

- **A test in `tests/`, not a script in `dev/` or a command of KnapSaC.**
  Its `TestDir` already keeps to the [rules for tests](../claude.md#tests)
  and [restricted file access](../../design/file-access.md): a new
  temporary directory outside every repository, `KNAPSAC_TEST_DIR`, and
  local remotes. A script would repeat this in shell, and a test command
  would add a feature to KnapSaC for this test alone. `knapsac run` builds
  only the executable that it runs, which is what the test is about.
- **Its setup** is the one of [*Submodules*](../claude.md#submodules): the
  commit checked out in `vendor/integrationtests` is cloned into the
  `TestDir`, without `.git` and without a `KnapSaC.lock`; the commit checked
  out in `vendor/stdlib` is fetched as branch `knapsac` into a bare
  repository there; and the `git` URL of the dependency on `stdlib` is
  replaced with that repository. It puts `KNAPSAC_SAC2C_WITHOUT_STDLIB`
  first in the `PATH` of KnapSaC, as the test of 22I1 does, and is skipped
  when the variable is not set. Each `knapsac run` has `--jobs 4`, as in
  that test.
- **The arguments come from the programs**, from the lines `SEQ`, `CHECK`
  and `MT` at their start, as in `test.sh`, not from the test. The programs
  are the `[[executable]]`s of `KnapSaC.toml`, so a program that upstream
  adds is run too. A variant is built and run only when its line exists:
  `SEQ` with `-t seq`, `CHECK` with `-t seq -check p`, and `MT` with
  `-t mt_pth`, each as `knapsac run <name> -t … -- <arguments>` in the
  clone's root. A line counts only when it starts with its word and a
  space, as `test.sh`'s `s/^SEQ //` reads it, so neither `nbody`'s `-CHECK`
  nor a line such as `SEQUENCE` counts. So `-check p` builds and runs five programs,
  without `fft`, `fmg` and `nbody`, which have no `CHECK` line: the
  programs that `test.sh` runs with it. The `Makefile` also builds `fmg_p`,
  which `test.sh` never runs.
- **`MT` runs with `SAC_PARALLEL=4`** in the environment of `knapsac run`,
  which the program gets. `test.sh`'s variable `MT` is not taken over: the
  test takes nothing from the user's environment.
- **Only the exit codes are checked.** Every `knapsac run` must exit with 0,
  which covers the build, the link with the package's modules and the run.
  A failure shows the program's output. The output is not compared: it
  contains times, and the results of `MT` can differ from `SEQ` in their
  last digits, because its reductions add in another order. Checking the
  results is for upstream (see
  [unplanned work](../unplanned-work.md#later-features)).
- **It runs with the other tests with the real `sac2c`**, so in
  `all_checks.py`. Each of the three variants builds the standard library's
  modules that it needs, which may take several minutes. If 22I3 finds that
  too slow, the test is linked to existing builds of the standard library
  instead; how is decided then.

- [x] **Design steps** (*Steps and phases* in doc/dev/claude.md).

- [x] 22D1: **Where the packages live** (stands alone). The two repositories
  are submodules in `vendor/`, which pin the commits that the tests use. The
  changes go into a branch `knapsac` of each upstream repository, so that
  others can try them before they are merged. Describe in the work
  instructions how commits are made in a submodule (only on `knapsac`, staged
  by path, the submodule's commit pushed before the commit of KnapSaC that
  points to it, with `git push --recurse-submodules=check`), and how a test
  uses the submodules without the network: a clone in `$TMPDIR` as a local
  Git remote, or a path dependency. IntegrationTests depends on the standard
  library with `branch = "knapsac"`, which becomes a version when both are
  merged. The `knapsac-test` branch of the starting points is dropped: it
  would only work without `real-directories`, so it could not serve other
  users. *Done when:* the work instructions and this phase say this, and I
  approve.

- [x] 22D2: **The standard library's package** (22D1). One package with
  `EXT_STDLIB` always on, unless this step finds a reason to split: a core
  and an extension package would form a cycle through `Array`, which imports
  `ArrayTransformApl` with `EXT_STDLIB`. The 15 `.xsac` files, which CMake
  only copies to a `.sac` name, are renamed to `.sac`. Decide what happens to
  `FULLTYPES`, to the CMake build on the branch, and how the tests use a
  `sac2c` that finds no installed standard library (see
  [a module that `sac2c` finds itself](../../design/versions-and-lock-file.md#a-module-that-sac2c-finds-itself)):
  `dev/scripts/with_sac2c.sh` now adds the one in `target/sac/stdlib`.
  *Done when:* this phase describes the package's configuration, and I
  approve.

- [x] 22D3: **Preprocessor options of a package: features and include
  directories** (22D2). Only the project's profiles give options, the same
  for every module, so a dependency cannot give its own modules a `-D` or a
  `-cppI`. The standard library needs both: its features (see *The standard
  library's package*), and `-cppI include` for `builtin.mac` and
  `templates.mac`. Decided for the features, after Cargo's:
  a `[features]` table maps a feature's name to the macros that it defines
  with `-D`, for the package's own modules only; `default` lists the default
  features. A dependency chooses them with `features = [...]` and
  `default-features = false`. A package's features in a build are the union
  of what everything in the build asks for, because each module is built once
  per build, so features must only add; the user guide says so, and that a
  feature that adds re-exported names can make them clash elsewhere. The
  project's own features come from `--features` and `--no-default-features`
  of `build`, `run` and `debug`. A feature that the chosen version does not
  define is an error after the versions are chosen, not a reason to choose
  another version. The macros of a package's features are part of the build
  keys and fingerprints of its modules; the lock file does not change.
  Features that turn on other features, and optional dependencies, go to
  unplanned work. Design the details, such as names, messages, the order of
  the `-D` options against the project's, and the help; and how a package
  gives its modules an include directory, or record that gap in unplanned
  work with the workaround of relative includes. *Done when:* the design
  pages and the user guide say this, and I approve.

- [x] 22D4: **The C code and the build script** (22D2). Check the standard
  library's C files against [C files](../../design/building-and-running.md#c-files):
  CMake compiles them with `-cc ccrmod` and they include `sac.h`, while
  KnapSaC uses `ccmod`; `-DHAVE_CONFIG_H` is left over, because `config.h`
  is no longer generated; headers such as `File.h` are found next to the C
  files. Write the build script: Flex and Bison make the C of
  `lex.FibreScan.o` and `FibreScan.tab.o`, and on CUDA targets `nvcc` makes
  `bench.o` from `bench.cu`. *Done when:* this phase describes the build
  script and every gap is a design change or in unplanned work, and I
  approve.

- [x] 22D5: **Targets and options** (22D2). The standard library builds for
  `seq`, `seq_checks` and `mt_pth` with `-maxoptcyc 2 -linksetsize 500` and
  warning flags of `-Xc`. IntegrationTests builds its programs with
  `-maxwlur 9 -maxwlmp 1` as `seq`, `seq` with `-check p` (not the target
  `seq_checks`), and `-t mt_pth`. Check that targets, profiles and the
  [options for `sac2c`](../../design/sac2c-options.md) cover these, and which
  options of the standard library are needed rather than tuning.
  *Done when:* this phase says how each variant is built, and I approve.

- [x] 22D6: **Running the integration tests** (22D1, 22D5). The programs
  take the arguments of the `SEQ`, `CHECK` and `MT` lines at their start
  (`nbody`'s `-CHECK` is switched off), and `test.sh` runs the `MT` variant
  with `SAC_PARALLEL=4` and checks neither output nor exit codes. Decide how
  they are run (`knapsac run`, a script in `dev/`, or a new test command),
  what is checked, where it runs (the checks, or its own script, because it
  needs a real `sac2c`), and how it keeps to the
  [rules for tests](../claude.md#tests) and
  [restricted file access](../../design/file-access.md). *Done when:* this
  phase says this, and I approve.

- [x] 22D7: **The fixes from the design check** (22D1 to 22D6). Change the
  documents as the design check decided:
  - **Submodules:** move *Submodules* from the design draft into the work
    instructions, and change the reference at the start of this phase. The
    user sets `git config push.recurseSubmodules check`.
  - **The packages in a test:** a test writes only into its own
    repositories. It checks that `git -C vendor/stdlib rev-parse --show-toplevel`
    is the submodule, then fetches the submodule's `HEAD` into its bare
    repository as `refs/heads/knapsac`, with the test directory's own Git
    environment. It takes IntegrationTests from its commit too: a clone in
    the test directory, after the same check, without the clone's `.git`.
  - **Restricted file access:** add the `-cppI` directories to the paths
    that KnapSaC checks before it gives them to `sac2c`. Tests run only
    programs and build scripts whose source is pinned in this repository,
    their own or a submodule in `vendor/`, and every path that KnapSaC gives
    them is in the test directory (`file-access.md` and
    `building-and-running.md`).
  - **`cpp-include`:** its value is checked for whitespace and the forbidden
    characters when `KnapSaC.toml` is read, so that a version with a bad
    value is invalid and skipped with a warning; and the full path is checked
    for every package, not only a path dependency.
  - **`-M` results in `target/`** are reused only if the hash of the
    package's other files is unchanged too.
  - **Smaller points:** the features' macros in the sentence about what the
    `-M` results depend on; where "no such feature" is reported, before
    scanning; the standard library as a declared package next to "modules
    that `sac2c` finds through `sac2crc`"; `default` as a feature name is an
    error, in `features` and in `--features`; `--features` is split on
    commas with spaces trimmed, an empty item is an error and a duplicate is
    ignored; only `build`, `run` and `debug` report a missing feature;
    `cpp-include` in `build.toml` is always a list; and a `SEQ`, `CHECK` or
    `MT` line counts only with a space after the word.
  - **The tests' time:** the test of 22I1 builds a copy of the standard
    library as the project. The tests of 22I1 and 22I3 give an explicit
    `--jobs`, and they never run at the same time: they are in two test
    files, which `cargo test` runs one after another, so no lock is needed.

  *Done when:* the documents say this, I approve, and the design check is
  repeated for this step.

Every gap that these steps find becomes a design change in this phase, or an
entry in [unplanned work](../unplanned-work.md) with the workaround that the
packages use until then.

- [x] **Design check** (*Procedures* in doc/dev/claude.md).
  The check found R1 to R9, which the user decided as recommended. 22D7 holds
  the design changes, and 22I4, 22I1 and 22I3 were revised for the code. In
  22D7, a shared lock between the tests of 22I1 and 22I3 became two test
  files, which `cargo test` runs one after another. The user approved 22D7
  and waived repeating the check for it.

- [ ] 16I12: **`sac2c` and its standard library from `vendor/`** (after
  16I11; moved from phase 16). Build `sac2c` from the submodule
  `vendor/sac2c`, and with it the standard library from `vendor/stdlib`, into
  `target/sac/`. `dev/scripts/with_sac2c.sh` uses these builds by default
  and builds them first when they are missing, so that `cargo clean` only
  costs time. `KNAPSAC_SAC2C_BUILD` and `KNAPSAC_STDLIB_BUILD` still name
  other builds, such as `/home/niek/sac/sac2c/build_p/`. `~/.sac2crc` stays
  inside the working directories. *Done when:* without these builds in
  `target/`, `dev/scripts/with_sac2c.sh cargo test with_the_real_sac2c`
  builds them inside the sandbox and the tests reach `sac2c`, with no
  failures that the user's local builds do not also give, nothing outside the
  working directories is written, and `all_checks.py` no longer gives the
  real `sac2c` tests the user's local builds.

  *Note:* the script and the documents are done (bcd8c63). `sac2c` was built
  in `target/sac/sac2c` inside the sandbox, with the files for `~/.sac2crc`
  in `target/sac/home/.sac2crc`; the user stopped the standard library's
  build at 72%, because the first build is not needed until this phase, and
  should run overnight, while the user sleeps. Until then, `all_checks.py`
  gives the real `sac2c` tests the user's local builds through
  `KNAPSAC_SAC2C_BUILD` and `KNAPSAC_STDLIB_BUILD` (af4984f). Left: run
  `dev/scripts/with_sac2c.sh cargo test --no-fail-fast with_the_real_sac2c`
  in the background, check the result, fix the script if the build fails,
  remove the local builds from `all_checks.py` and from the row in
  `all-checks.md`, remove the user's old standard library build in
  `target/stdlib/` (the user agreed), and tick the step. No decisions are
  open.

  *Note:* during 22D4, `target/sac/sac2c` was configured again with CUDA
  (the old `CMakeCache.txt` and `knapsac-built` are kept aside as
  `*.no-cuda`), and its build failed in `libsac-cuda` with GCC 16 (see
  *22D4* in `to_review.md`). The user asked for this order, without stopping
  to ask in between: remove the build in `target/sac/sac2c` completely and
  build `sac2c` from scratch with `-DCUDA=ON`. If that fails, remove it again
  and build it with `-DCUDA=OFF`. Once `sac2c` works, build the standard
  library in `target/sac/stdlib` again from scratch, with CUDA if `sac2c`
  has it. `dev/scripts/with_sac2c.sh` passes no `-DCUDA` now, so CMake finds
  CUDA by itself.

- [ ] 22I4: **Features and include directories of a package** (22D3, 22D7;
  after 16I12). In KnapSaC: `cpp-include` in `[package]`, `[features]`, and
  `features` and `default-features` of a dependency, with their checks, as
  [the configuration file](../../design/configuration-file.md#features)
  says; a package's features in a build as the union of every declaration and
  of `--features` and `--no-default-features` of `build`, `run` and `debug`,
  with the error for a feature that the locked version does not define; the
  `-cppI` and `-D` of a package in its calls of `sac2c`, also with `-M` and in
  `knapsac debug`; the macros in the build key, with format `3`, and in
  `build.toml`; the scan key of scan entries and fingerprints; the
  fingerprint's new input; the check of the `-cppI` directories as paths
  given to `sac2c`; and the reuse of a `-M` result in `target/` only when the
  package's other files are unchanged too. The user guide is not written yet (17I2), so only
  its plan in `doc/dev/docs.md` has the page *Features*. *Done when:* tests
  show, with a stand-in for `sac2c`, that a dependency's module gets `-D`
  for its default features, for a feature that another declaration asks for,
  and none with `default-features = false` from every declaration; that
  `--features` reaches the project's executables and `--no-default-features`
  turns its defaults off; that `-cppI` reaches the package's own modules and
  `-M`, but not a module that uses them, nor the C files; that other features
  give another build key and scan key, and build a module in `target/`
  again; that a change to an included file in `target/` scans the module
  again; and that a missing feature, a bad name, `default` as a feature, a
  bad item of `--features`, a macro with `SAC_`, and a `cpp-include`
  directory outside the package or with whitespace in its path, also in a
  Git package, are errors or warnings with the messages of the design.

- [ ] 22I1: **The standard library as a package** (22D1, 22D2, 22D3, 22D4,
  22D5, 22D7; after 20I5, 22I4). On the standard library's branch `knapsac`: rename
  the 15 `.xsac` files and their lines in `cmake/sac-core-ext.txt` to `.sac`,
  and write `KnapSaC.toml` and `knapsac-build-c.sh`, as *The standard
  library's package*, *The C code and the build script*, *Targets and options* and the design say. In KnapSaC: the second `sac2crc` of
  `dev/scripts/with_sac2c.sh`, without the standard library, with a second
  wrapper that sets `SAC2CRC` to it in its own text, also when
  `KNAPSAC_STDLIB_BUILD` names another build; and
  `KNAPSAC_SAC2C_WITHOUT_STDLIB`. CUDA is left out until the decision in
  *22D4* in `to_review.md`. *Done when:* the CMake build of the branch
  still builds every module for `seq`;
  `with_the_real_sac2c_builds_the_standard_library` builds a clone of the
  package as the project, as *The standard library's package* says, and is
  skipped without
  `KNAPSAC_SAC2C_WITHOUT_STDLIB`; its time is noted in the commit; and the
  rest of this phase's design says. If the test is too slow for the checks,
  stop and ask.

- [ ] 22I2: **The integration tests as a package** (22D1, 22D5; after 22I1).
  Write the configuration of IntegrationTests on its branch `knapsac`, with a
  dependency on the standard library's branch `knapsac`, as *Where the
  packages live* says, and the profile `tests` on its eight executables, as
  *Targets and options* says. *Done when:* this phase's design says.

- [ ] 22I3: **Running the integration tests** (22D6, 22D7; after 22I2).
  Write `with_the_real_sac2c_runs_the_integration_tests` in `tests/run.rs`,
  as *Running the integration tests* says. *Done when:*
  `dev/scripts/with_sac2c.sh cargo test --no-fail-fast with_the_real_sac2c`
  runs every variant that has its line, 21 runs of the eight programs, each
  exiting with 0; the test is skipped without
  `KNAPSAC_SAC2C_WITHOUT_STDLIB`; and its time is noted in the commit. If
  it is too slow for the checks, stop and ask how to link it to existing
  builds of the standard library.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

  *Note:* the user asked for this review to cover the whole of KnapSaC, not
  only what this phase changed: all of its design, code, tests and
  documentation, with the same points to look for. After this phase, KnapSaC
  is to be ready for testing by real users, so the review also looks for what
  stands in the way of that, such as unclear messages, missing or outdated
  documentation for a first user, and rough edges in everyday commands. The
  subagent may be split by area if one cannot read everything; the findings
  are still handled together.

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
