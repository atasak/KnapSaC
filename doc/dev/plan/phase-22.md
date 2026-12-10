# Phase 22: the standard library and the integration tests as packages

This phase turns [SacBase/Stdlib](https://github.com/SacBase/Stdlib) and
[SacBase/IntegrationTests](https://github.com/SacBase/IntegrationTests) into
KnapSaC packages. It has two aims: to find out whether the package
configuration can describe real SaC projects, and to use the two packages as
integration tests that show that KnapSaC works as intended. It comes after
[phase 16](phase-16.md), because the standard library compiles C code and
generates files, which needs C files and build scripts.

What is known about the two repositories now: Stdlib is built with CMake, for
each target in `TARGETS` (`seq`, `seq_checks` and `mt_pth` by default), in its
own build tree. Its modules are in `src/auxiliary`, `numerical`, `random`,
`stdio`, `structures`, `system` and `utrace`, split into core and extension
modules by `cmake/sac-core-ext.txt`. About 130 C files are compiled with
`sac2c -Xp -I… -cc ccrmod`, with `-DHAVE_CONFIG_H` and a `config.h` that
`cmake/config.cmake` generates. Each `.xsac` file is copied to a `.sac` file
before it is compiled, `stdio/src/FibreIO` has a Flex and a Bison file, and
CUDA targets add `bench.cu`. IntegrationTests has eight programs in `src/`,
built by a `Makefile` with `-maxwlur 9 -maxwlmp 1`, as `seq`, with
`-check p` and with `-t mt_pth`. `test.sh` runs them with the arguments of the
`SEQ`, `CHECK` and `MT` lines at the top of each program, and checks neither
their output nor their exit codes.

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

**Where the packages live:** the `KnapSaC.toml` files and other changes go
into the two repositories, which belong to SacBase. Decide whether they are
branches of forks, proposed upstream, or copies in this repository, and which
commit of each one the tests use, so that a change upstream does not break
KnapSaC's checks.

**Splitting the standard library:** one package, or one per directory of
`src/`, or a core and an extension package following `sac-core-ext.txt`.
Write down the dependencies between them, and which split the configuration
can express.

**The standard library and `sac2c`:** `sac2c` finds an installed standard
library itself, through `sac2crc`. A package with the same modules runs into
[a module that `sac2c` finds itself](../../design/versions-and-lock-file.md#a-module-that-sac2c-finds-itself).
Decide how the tests use a `sac2c` without an installed standard library, or
how the design allows a package to take its place.

**Generated SaC files:** the `.xsac` copies and the Flex and Bison output are
generated before `sac2c` sees them. Check whether a
[build script](../../design/building-and-running.md#build-scripts) may make
SaC files, or only objects and libraries, and whether Flex and Bison are
allowed as tools that it runs. This is the most likely gap.

**C code:** the C files, the generated `config.h`, the include directories of
`include/` and of the build, and `-DHAVE_CONFIG_H`. Check them against
[C files](../../design/building-and-running.md#c-files) and the libraries for
`linkwith`. Decide what happens to `bench.cu` on CUDA targets.

**Targets and options:** Stdlib builds for several targets, and
IntegrationTests for three variants. Check that targets, profiles and the
[options for `sac2c`](../../design/sac2c-options.md) cover them, including
`-check p`, `-maxwlur` and `-linksetsize`.

**Running the integration tests:** KnapSaC has no `knapsac test`. Decide how
the programs and their arguments are run: with `knapsac run`, a script in
`dev/`, or a test command, which would be a new design. Also decide whether
the run checks output or only exit codes, where it runs (the checks, or
separately, because it needs the network and a real `sac2c`), and how it keeps
to the [rules for tests](../claude.md#tests) and
[restricted file access](../../design/file-access.md).

**A test branch of dependencies:** without `real-directories`, KnapSaC uses
the branch `knapsac-test` of a dependency's repository if it exists, and its
default branch otherwise, so that the two packages can be tested from branches
with their `KnapSaC.toml` before it is upstream. Decide how this fits the
versions of the lock file, and how a test sees which branch was used.

**Gaps:** every gap that the refactor finds becomes a design change in this
phase, or an entry in [unplanned work](../unplanned-work.md) with the
workaround that the packages use until then.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 22I1: **The standard library as packages** (this phase's design; after
  20I5). Write the configuration and build scripts of the standard library,
  as the design says. *Done when:* this phase's design says.

- [ ] 22I2: **The integration tests as a package** (this phase's design; after
  22I1). Write the configuration of IntegrationTests, with a dependency on the
  standard library. *Done when:* this phase's design says.

- [ ] 22I3: **Running the integration tests** (this phase's design; after
  22I2). Run the programs of IntegrationTests with KnapSaC, as the design
  says, and add the run to the checks or to its own script. *Done when:* this
  phase's design says.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
