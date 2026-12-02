# Phase 15: building and running

This phase builds dependencies in the central cache and projects in their own
directory, by calling `sac2c`. It has no design steps or design check, because
[phase 10](phase-10.md) designs it. The steps are a starting point, which phase
10 revises. Phase 10 gave each step a *Done when*.

Most tests use a stand-in for `sac2c`: a small program that records each call
and its working directory, and writes the files that `sac2c` would write. Tests
that need the real `sac2c` are skipped with a clear message if it is not
installed.

- [ ] 15I4: **The settings file and the build identity** (10D6, 10D9; after
  14I4). Read the settings file at the default location or from
  `KNAPSAC_SETTINGS`, which only the program reads, with `jobs` and `target`.
  Find the targets from `-t`, which `knapsac build` accepts several times, or
  else the settings or `default_sbi`. Compute the build
  identity from the format, the target, the options, `sac2c -V`, the hash of
  `sac2c -t <target> -prsc`, and the trees that `sac2c` finds through
  `sac2crc`. Run every call of `sac2c` in a new empty directory, with absolute
  paths, and refuse a project directory with the characters that the design
  forbids. *Done when:* tests show the defaults, a missing settings file, an
  unknown field, that `-t` takes precedence over the settings, that a changed
  `-prsc` output, option or tree gives another identity, that each call runs in
  an empty directory that is removed afterwards, and that a project directory
  with a space is refused.
- [ ] 15I5: **The module graph** (10D6; after 15I4, 13I3). Find the modules
  that each file uses with `sac2c -t <target> <options> -M`, starting at the
  project's modules and executables, and only for what is needed. Keep the
  results of a package in the cache in a scan entry, and those in `target/` with
  the fingerprints, by the hash of the file's contents. Check that each module
  used is in the file's own package, in a direct dependency, or found through
  `sac2crc`, and report the design's errors for a module that is not declared, a
  module that no package provides, and a cycle between modules. *Done when:*
  tests show that an unused module of a dependency is not scanned, that a scan
  entry is reused, that an unchanged file is not scanned again, each error of
  the design, and that packages that depend on each other in a cycle without a
  cycle between their modules are accepted.
- [ ] 15I1: **Building modules in the cache** (10D4, 10D6; after 15I5). Decide
  for each module where it is built. Compute build keys, and build each missing
  module in its own build entry with the calls of the design, through `tmp/`,
  with `build.toml`. Pass every module that it uses, directly or indirectly,
  with `-T` and `-L`. Check that `sac2c` made the tree. Run up to `--jobs`
  calls at once, the default from the settings or 1, and start a module only
  when the modules that it uses are built. When a call fails, start no new
  calls, wait for the running ones, and print the failed call with its output.
  Record use in `.built` and `.compiled`. *Done when:* tests show the calls of
  the design's example for `Twiddle` and `Fft`, that an existing entry is
  reused, that a failed build leaves no entry and no `tmp/` directory, that a
  file that declares another module is an error, that a module that uses a path
  dependency is not built in the cache, that with `--jobs 2` independent modules
  run at once and a module waits for those that it uses, that another target or
  option gives another entry, and that two processes that need the same module
  build it once.
- [ ] 15I2: **`knapsac build`** (10D6, 10D9; after 15I1, 14I3). Build the
  modules of the project, of its path dependencies and of the packages that use
  them in `target/<target>/modules/`, and the executables in
  `target/<target>/bin/`, with fingerprints and `target/build.lock`, as the
  design describes. Print the lines of the design, with `sac2c`'s warnings only
  for the project and its path dependencies, and each call's output as one
  block. *Done when:* tests show the calls of the design's example, that a
  second build compiles nothing, that a change to `Utils.sac` compiles `Utils`,
  `Matrix`, `Solve` and `bench` and nothing in the cache, that a change to
  another file of a package, such as a header, compiles its modules again, that
  a file changed and changed back compiles nothing, that a failed module has no
  fingerprint and is compiled again, and that builds for two targets exist side
  by side, also from one command with `-t seq -t mt_pth`, whose calls share
  `--jobs` and stop together on a failure. With the real `sac2c`, a test shows that the program uses the
  dependencies' modules and not other modules with the same name in the
  directory where KnapSaC is run.
- [ ] 15I3: **`knapsac run`** (10D6; after 15I2). Build only what one
  executable needs, and run it in the current directory with the arguments after
  `--`. Choose the executable by name, or the only one. Exit with the program's
  exit code, and record use in `.ran`. *Done when:* tests show that an unneeded
  executable is not built, the error that lists the names when there are
  several, the arguments and the exit code; and with the real `sac2c`, that the
  program finds the module libraries of its dependencies in the cache and in
  `target/`.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
