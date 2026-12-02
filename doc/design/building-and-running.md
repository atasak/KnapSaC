# Building and running

> **Outline.** Step 10D6 designs this page.

KnapSaC calls `sac2c`, and `sac2c` does not call KnapSaC. `knapsac build` gets
and builds the dependencies, and passes their locations to `sac2c` with options
such as `-T`, `-L`, `-o` and `-olib`. How `sac2c` uses these is on
[the SaC compiler page](sac-compiler-integration.md).

## Decided

- **A project is built in `target/`** in its own directory. `knapsac init`
  puts `/target/` in `.gitignore` (see
  [the configuration file](configuration-file.md#git)).

## To design

- How the libraries and executables of a package are built, and how a library's
  directory is passed to `sac2c`, whose search path for trees also contains
  `.`.
- How a package is built in the [central cache](central-cache.md), and a project
  in its own directory, in which order, and with which options for `sac2c`.
- What identifies a build, such as the commit, the builds of its dependencies,
  the version of `sac2c`, the target and the options.
- How programs find their libraries at run time. Build entries in the
  [cache](central-cache.md#everything-that-is-missing-is-made-again) can be
  removed, so perhaps by copying the libraries into `target/`.
- What `<build-key>` contains and what is in a
  [build entry](central-cache.md#layout).
- `knapsac build` and `knapsac run`, with the exact calls of `sac2c` for an
  example project.
- The order of the modules, from the modules that
  [`sac2c -M`](sac-compiler-integration.md#listing-a-files-dependencies) lists
  for each file. This needs a rule for which file holds which module, such as
  module `X` in `X.sac`, the rule that SaC's CMake files use. The same graph
  shows cycles between modules, and modules that no package, dependency or
  `sac2crc` provides, which KnapSaC can report before it calls `sac2c`.
