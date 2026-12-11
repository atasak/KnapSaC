# Building and running

KnapSaC calls `sac2c`, and `sac2c` does not call KnapSaC. `knapsac build` gets
the dependencies, and builds the modules that the project needs, one call of
`sac2c` per module, in the order of the modules. It passes the locations of the
built modules to `sac2c` with `-T` and `-L`. How `sac2c` uses these is on
[the SaC compiler page](sac-compiler-integration.md).

## Overview

`knapsac build` and `knapsac run` do this:

1. **Read the configuration** of the project and its path dependencies, and
   check the lock file, choosing versions again if it no longer fits (see
   [versions](versions-and-lock-file.md#when-the-lock-file-changes)).
2. **Make the source entries** of the locked packages that are not in the
   [central cache](central-cache.md) yet, and decide the
   [features](configuration-file.md#which-features-are-on) of every package.
   A feature that a package does not define is an error here, before any
   module is scanned, because the macros are part of the scan key.
3. **Ask `sac2c` about itself:** its version, its configuration for the
   [target](#targets), and the trees that it finds through `sac2crc`.
4. **Make the module graph:** which modules each module and program uses, from
   [`sac2c -M`](#the-module-graph), starting at the project's modules and
   executables.
5. **Check the graph:** modules that are missing or not declared, cycles, and
   [conflicts](versions-and-lock-file.md#conflicts) between module names.
6. **Build the modules that are missing**, in the cache or in `target/`, in the
   order of the graph, and then the executables, each with its
   [C files](#c-files) and after its package's [build script](#build-scripts).

Every conflict and every error in steps 1 to 5 stops the command before `sac2c`
compiles anything.

## Only what is needed

KnapSaC builds **modules, not whole packages**. The modules that are needed
are:

- every module of the project's library;
- for `knapsac build`, every executable of the project, and for `knapsac run`,
  only the executable that is run;
- every module that one of these uses, directly or indirectly.

A module of a dependency that nothing uses is never built. Packages may depend
on each other in a cycle (see
[versions](versions-and-lock-file.md#cycles)): their modules are simply built in
the order of the module graph, which has no cycles.

## Targets

`sac2c` has several backends and variants, which it calls targets, such as
`seq`, `seq_checks`, `mt_pth` and `cuda` (see
[the SaC compiler](sac-compiler-integration.md#targets)). All modules of one
build are built for the same target, so that `sac2c` never falls back to a
module of another variant.

- **The target is chosen** with `-t <name>`, as in `sac2c`, or else with
  `target` in the [settings file](#the-settings-file), or else it is
  `default_sbi`, `sac2c`'s own default.
- **A target's name** consists of ASCII letters, digits and `_`, and is at most
  64 characters long, as the names in `sac2crc`, such as `mt_pth` and
  `default_sbi`. It is checked when it is read from `-t` or the settings file,
  because it becomes part of the path `target/<target>/`. Whether `sac2c` knows
  the target is left to `sac2c`.
- **KnapSaC always passes `-t <name>`** to `sac2c`, also for the default.
- **The target is part of every build:** of the [build key](#build-keys) of a
  module in the cache, and of the directory in `target/`. Builds for several
  targets exist side by side.
- **`knapsac build` can build several targets at once,** such as
  `knapsac build -t seq -t mt_pth -t cuda`. All of them get the same options.
  `knapsac run` takes one target, because it runs one program.

### Several builds in one command

**A build** is everything that one command builds for one target with one
[profile](sac2c-options.md#profiles). `knapsac build` makes one build for each
target, and for each profile that its library and executables get: with
`-t seq -t mt_pth` and an executable with the profile `release`, it makes four
builds.

- **Each build has its own module graph** and its own directory in
  [`target/`](#in-target).
- **A module that several builds need with the same options** is built once,
  in the cache.
- **The builds share the [`--jobs`](#in-parallel) limit,** and a failure stops
  all of them.

## Options for `sac2c`

`sac2c`'s other options, such as `-O3`, `-g` or `-check c`, are options of
`knapsac build`, `knapsac run` and `knapsac debug` too. Options with one dash
belong to `sac2c`, and KnapSaC's own options have two dashes. Every module of a
build gets the same options, and they are part of its build key and
fingerprint, in their order. A project can record options in profiles in its
`KnapSaC.toml`. How KnapSaC reads them, which options it allows, the profiles,
and the table of options that KnapSaC takes from `sac2c`'s source code are on
[options for `sac2c`](sac2c-options.md).

## Where a module is built

- **In the central cache**, if its package and the packages of all modules that
  it uses, directly or indirectly, come from the index or from Git. This
  includes Git dependencies with `branch` or `rev`, because they are locked to a
  commit. Every project can reuse such a build.
- **In the project's `target/`** otherwise. These are the modules of the
  project, of its path dependencies, and of every package whose modules use
  one of their modules. The last happens when a path dependency replaces a
  package deep in the tree (see
  [where a package comes from](versions-and-lock-file.md#where-a-package-comes-from)).
  A path dependency is built in the project's `target/`, not in its own.

A package from the index or from Git cannot itself depend on a path (see
[the configuration file](configuration-file.md#dependencies)).

### In the cache

Each module has its own [build entry](central-cache.md#layout),
`build/<package-key>/<module>/<build-key>/`, which holds its tree and its module
library. It is made like every other entry: in `tmp/`, and renamed when it is
complete (see [making an entry](central-cache.md#making-an-entry)).

- **The `rpath` of a module library built in `tmp/`** points into `tmp/`, which
  no longer exists after the rename. This does no harm: a program links every
  module library that it uses, also indirectly, by itself
  (`BuildDependencyClosure` in `modules/dependencies.c`), and the system's
  loader finds them all through the program's own `rpath`. A library that is
  already loaded is not looked up again.
- **The entry also holds `build.toml`**, which records the inputs of the
  [build key](#build-keys), so that a person can see what the build was made
  from. KnapSaC does not read it. It has a field for each input, in the order
  of the table: `format`; `package-key`, `commit` and `dir`; `module`;
  `target`; `options`, a list with each option as the build gave it, without
  those that only change the output; `macros`, the macros of the package's
  [features](configuration-file.md#features) in the build, sorted;
  `cpp-include`, the package's
  [preprocessor include directories](configuration-file.md#preprocessor-include-directories)
  as `KnapSaC.toml` gives them, always as a list, also when the file gives
  one string, and empty without the field, which the build key does not need
  because the commit holds them; `sac2c-version`, the output of
  `sac2c -V`; `configuration`, the whole SHA-256 of the output of
  `sac2c -t <target> -prsc` in hexadecimal; a `[[tree]]` table for each tree,
  with its `path`, its `size` and its time of change `modified`, in UTC; and
  `[uses]`, with the build key of each module that it uses directly. For
  `Fft` in [the example](#an-example):

  ```toml
  format = 3
  package-key = "fft-8c21d07e95a3b146"
  commit = "a4e17c3b90d25f68e1b7c4a09d3f62e85b1c7a40"
  dir = "."
  module = "Fft"
  target = "seq"
  options = []
  macros = []
  cpp-include = []
  sac2c-version = """
  sac2c 2.1.0
  """
  configuration = "5f0c9a7e…"

  [[tree]]
  path = "/usr/local/lib/sac2c/2.1.0/modlibs/tree/host/seq/libStdIOTree.so"
  size = 1048576
  modified = 2026-11-30T09:12:44.25Z

  [uses]
  Twiddle = "a41c09e7d2f35b80"
  ```

### Build keys

`<build-key>` is the first 16 hexadecimal digits of the SHA-256 of these
inputs, written in a fixed order:

| Input | Why |
|---|---|
| The format of the builds, now `3` | A later KnapSaC that builds differently gets new keys. |
| The package key, the commit and the package's directory | The source code. |
| The module's name | Each module has its own entry. |
| The target | `-t`. |
| The [options for `sac2c`](#options-for-sac2c), in their order, except those that [only change the output](sac2c-options.md#classes-of-options) | They change the code that `sac2c` makes. |
| The macros of the package's [features](configuration-file.md#features) in the build, sorted | `-D` changes what the preprocessor keeps. |
| The output of `sac2c -V` | The version of `sac2c`. |
| The SHA-256 of the output of `sac2c -t <target> -prsc` | The configuration for the target, such as the C compiler and its flags, and the search paths. |
| The path, size and time of change of every tree that `sac2c` finds through `sac2crc` | A standard library that is built again gives new builds. KnapSaC lists these trees anyway, to check [module names](versions-and-lock-file.md#a-module-that-sac2c-finds-itself). |
| The build keys of the modules that it uses directly | The modules that it was compiled against. Their keys cover what they use in turn. |

The `-M` results of the package are part of the key through the commit, the
target, the options, the macros of the features and the version of `sac2c`. A module that uses a module built in
`target/` is itself built in `target/`, so every module that a key refers to has
a key.

The inputs that do not depend on the module, the format, the target, the
options, the version and configuration of `sac2c` and the trees, form the
**build identity**, which `target/` uses too. The macros of the package's
features are not part of it, because they differ per package. The package's
[preprocessor include directories](configuration-file.md#preprocessor-include-directories)
need no input: the commit holds `KnapSaC.toml`, and their absolute paths
follow from the package key and the commit.

### In `target/`

```text
target/
├── build.lock                              held while the project is built
└── <target>/
    └── <profile>/                          the profile's name, or default
        ├── modules/<package>/<Module>/     -o of each module built here
        ├── script/<package>/               the output of a build script
        ├── bin/<executable>                the executables
        ├── fingerprints/modules/<package>/<Module>.toml
        ├── fingerprints/bin/<executable>.toml
        ├── fingerprints/script/<package>.toml
        ├── work/<n>/                       the working directories of sac2c
        └── debug/<package>/<Module>/,      kept by knapsac debug
            debug/exec/<executable>/
```

- **Each [build](#several-builds-in-one-command) has its own directory,**
  `target/<target>/<profile>/`, so builds with other profiles exist side by
  side, and switching between them builds nothing again. Options on the
  command line do not get a directory of their own: they are in the
  fingerprints, so changing them builds the modules in `target/` again.
- **A module in `target/`** is built in place, in
  `target/<target>/<profile>/modules/<package>/<Module>/`, without `tmp/`. Its
  fingerprint shows whether it is complete: KnapSaC removes the fingerprint
  before it calls `sac2c`, and writes it after the call succeeds.
- **A module or executable in `target/` is up to date** only if its
  fingerprint matches and its output exists: the module's tree, or
  `bin/<executable>`. A removed output is built again, without
  `knapsac clean`. The same holds for a [build script](#build-scripts): its
  output directory, `script/<package>/`, must exist, or the script runs again.
- **To build several targets at the same time,** one command is given all of
  them, rather than one command per target, because two commands in one
  project wait for each other (see [the project lock](#the-project-lock)).

### The project lock

`target/build.lock` keeps two KnapSaC commands in one project apart, in the
same way as the locks of
[the cache](central-cache.md#using-the-cache-at-the-same-time): a command that
cannot get it waits, and prints once
`Waiting for another KnapSaC process that uses this project`.

| Command | `target/build.lock` | `cache.lock` |
|---|---|---|
| `knapsac build` | from before it reads `KnapSaC.lock` until it ends | shared, after `build.lock`, until it ends |
| `knapsac run` | from before it reads `KnapSaC.lock` until the program starts | shared, after `build.lock`, until the program starts |
| `knapsac debug` | from before it reads `KnapSaC.lock` until it ends, so also during its call of `sac2c` | shared, after `build.lock`, until it ends |
| `knapsac update` | from before it reads `KnapSaC.lock` until it ends, also with `--dry-run` | shared, after `build.lock`, until it ends |
| `knapsac clean` | for the whole command | not taken |
| `knapsac cache list` | not taken | shared, for the whole command |
| `knapsac cache clean` | not taken | exclusive, for the whole command |
| `knapsac init` | not taken | not taken |

- **Only one command at a time reads and writes `KnapSaC.lock`,** so two
  commands never both choose versions and write it.
- **`build.lock` always comes before `cache.lock`,** and they are released in
  the reverse order. No command waits for `build.lock` while it holds
  `cache.lock`, so two commands never wait for each other.
- **A project without `target/` gets one,** with only `build.lock`, also from
  `knapsac update`. [`knapsac init`](configuration-file.md#knapsac-init) has
  Git ignore `target/`.
- **`knapsac run` releases both locks before it starts the program**, after it
  records the use of the build entries, as Cargo does. While the program runs,
  another command can build the project again and replace the executable or
  the modules in `target/`, and `knapsac cache clean` can remove build entries
  that the program uses. The program may then fail. This is accepted, so that
  a program that runs for a long time does not block other commands.
- **A command line that `knapsac debug --command-only` prints** is run by hand
  without any lock.

## Fingerprints: what changed in `target/`

Path dependencies are not in the cache, and the lock file records no times, so
KnapSaC keeps a **fingerprint** of each module and executable that it builds in
`target/`. A module is built again when its fingerprint changes. The
fingerprint is the SHA-256 of:

- the build identity, which includes the target and the options;
- the macros of the package's [features](configuration-file.md#features) in
  the build, sorted, and its
  [preprocessor include directories](configuration-file.md#preprocessor-include-directories)
  as absolute paths, in their order. `KnapSaC.toml` is not one of the other
  files below, so they must be named here;
- the contents of the module's file;
- the contents of the **other files of its package**: every file in the
  package's directory except `target/`, `.git/`, `KnapSaC.toml`,
  `KnapSaC.lock`, its [temporary file](versions-and-lock-file.md#fields)
  `.KnapSaC.lock.tmp`, the files of its modules and executables, and subdirectories
  that have their own `KnapSaC.toml`. These may be headers, which `sac2c -M`
  does not list (see
  [the SaC compiler](sac-compiler-integration.md#listing-a-files-dependencies));
- the fingerprints or build keys of the modules that it uses directly.

**Symbolic links are not followed.** In the other files of the package, a
symbolic link counts with its path and the path that it points to, so changing
the link changes the fingerprint, but what it points to does not. Files that are
neither regular files, directories nor links, such as FIFOs and sockets, are
left out. Links in a library are errors (see
[the configuration file](configuration-file.md#library)).

The fingerprint of an executable is made in the same way, from its `main`
file. KnapSaC compares contents, not times of change, so restoring a file or
switching a Git branch back does not rebuild anything.

`fingerprints/modules/<package>/<Module>.toml` holds the fingerprint, and the
`-M` result of the file: `scan-key`, the hash that names a
[scan entry](#the-module-graph), `source`, the SHA-256 of the file's contents,
`others`, the SHA-256 of the other files of its package, `uses`,
the modules that the file uses, `objects`, the objects that it links, and
`libraries`, the libraries of `linkwith`. If neither the file's contents, the
other files nor the scan key changed, KnapSaC reuses that result without
calling `sac2c -M`. The scan key counts because the result depends on the
options, such as `-D`, and the options on the command line have no directory
of their own. The other files count because a file that the module includes,
such as a macro file in a
[preprocessor include directory](configuration-file.md#preprocessor-include-directories),
can add a `use`, an `import` or a `#pragma linkobj`. So a change to any file
of the package scans all its modules in `target/` again, as it already builds
them again. A missing `others` counts as a change.
`fingerprints/bin/<executable>.toml` holds the same for an executable.

## The module graph

KnapSaC knows which file holds which module from the file's name: module `X`
is in `X.sac` in the library of its package (see
[the configuration file](configuration-file.md#library)). It finds the modules
that a file uses with:

```text
sac2c -t <target> [-cppI <dir> …] [-D <macro> …] <options> -M <file>
```

`-cppI` and `-D` are the package's own, as in the
[call that builds the module](#one-call-per-module). `<options>` are the
options of the build, without those that
[only change the output](sac2c-options.md#classes-of-options), so that `-v`
cannot add lines to the output that KnapSaC reads. From its output, it takes
`lib<X>Tree<variant><ext>` as a use of module `X`.
`use` and `import` both count, because both need the module's tree.
`lib<X>Mod<variant><ext>` is skipped. A line `-l<name>` is a `linkwith`,
which KnapSaC keeps as one of the file's **libraries**, `<name>` without the
`-l`, such as `m`. Every other line is the string of a `linkobj`, which
KnapSaC keeps as one of the file's **objects**, to find its
[C files](#c-files). Both keep the order of the `-M` result. The libraries
only decide the third [include directory](#c-files) of the module: the
linker gets `-l<name>` from `sac2c` itself.

- **For a package in the cache**, the results go in a **scan entry**,
  `scan/<package-key>/<commit>/<scan-key>.toml`, a file with the modules that
  each module of the package uses. `<scan-key>` is a hash of the
  [build identity](#build-keys), the macros of the package's
  [features](configuration-file.md#features) and its
  [preprocessor include directories](configuration-file.md#preprocessor-include-directories),
  absolute, because the result depends on the target, the options, `sac2c`,
  `-D` and `-cppI` (see [the central cache](central-cache.md#layout)). A
  module in `target/` uses the same scan key for the `-M` result in its
  fingerprint. It
  has a table for each module, named after it, with `uses`, the modules that
  it uses, `objects`, the objects that it links, and `libraries`, the
  libraries of `linkwith`, such as `libraries = ["m"]`. It is made for all modules of the package at
  once, through `tmp/` like every other entry, and is needed to compute build
  keys even when every module is already built. `sac2c -M` reads the files in
  the package's source entry, which never changes, but runs in an
  [empty directory](#the-working-directory), like every call of `sac2c`.
- **If `sac2c -M` fails for a module in a scan entry,** for example because the
  preprocessor finds an `#error` for this target, the scan entry is still made.
  It records for that module that `-M` failed, with `sac2c`'s exit code and
  output, as `exit-code` and `output` instead of `uses`, `objects` and
  `libraries`. Only when a build uses that module does KnapSaC stop with an error,
  which shows the recorded output. A later command gives the same error without
  calling `sac2c` again, which is right, because the scan key covers
  everything that the result depends on. A module that nothing uses never
  gives an error.
- **This only applies when `sac2c -M` exits normally** with an exit code
  other than 0. When a signal stops it, for example because the system runs out
  of memory or the user presses Ctrl-C, the failure does not come from the
  module, so storing it would keep it after the cause is gone. That is an error
  at once, and no scan entry is made. So is a `sac2c` that cannot be started.
- **For a module in `target/`**, the result is kept in its
  [fingerprint](#fingerprints-what-changed-in-target). Such a module is only
  scanned when it is needed, so a failed `-M` is an error at once.

### Checks

Each module that a file uses must be one of these:

- a module of the file's own package;
- a module of a package that the file's package declares as a direct
  dependency;
- a module that `sac2c` finds through `sac2crc`, such as one of the standard
  library.

A package that uses a module of an indirect dependency would break when that
dependency is dropped further down. These are errors:

```text
error: module Solve in package solvers uses Blas, which solvers does not declare
  Blas is in package blas (matrix → fft → blas)
  Add blas to the [dependencies] of solvers.
```

```text
error: module Solve in package solvers uses Lapack, which no package provides
  src/solvers/Solve.sac
  No dependency of solvers has a module Lapack, and sac2c does not find one.
```

A cycle between modules is an error that shows the cycle (see
[versions](versions-and-lock-file.md#cycles)).

## The calls of `sac2c`

### Finding `sac2c`

KnapSaC uses the `sac2c` of the global option `--sac2c <path>`, else that of
the environment variable `KNAPSAC_SAC2C`, else the one that `PATH` gives.

- **A value is read as a shell reads a command:** without `/`, such as
  `sac2c_d`, it is looked up in `PATH`; with `/`, it is a path, and a relative
  path is relative to the current directory.
- **Only a command that calls `sac2c` looks for it:** `knapsac build`,
  `knapsac run`, `knapsac debug`, and `-h <page>`. The other commands work
  without `sac2c`.
- **If no `sac2c` is found**, or the given path is not a file that can be run,
  the command stops with an error that says where KnapSaC looked:

  ```text
  error: sac2c not found in PATH
    Give its location with --sac2c <path> or KNAPSAC_SAC2C.
  ```

  ```text
  error: sac2c not found: /opt/sac/bin/sac2c (from KNAPSAC_SAC2C)
  ```

- **The path is not part of the [build identity](#build-keys)**, which already
  holds the output of `sac2c -V` and of `-prsc`. The same `sac2c` under another
  path gives the same builds.
- **Without [`real-directories`](file-access.md#the-feature-real-directories)**
  the path is not checked against the test directory, because KnapSaC only
  looks it up and runs `sac2c` (see
  [what KnapSaC may read outside](file-access.md#reading-outside-the-test-directories)). Tests use a stand-in for `sac2c` in their test directory, or the
  installed one.
- **The library takes the path from its caller,** as for the
  [settings](#the-settings-file).

### The working directory

`.` is in `sac2c`'s search paths, and is the first place where it looks for
objects of `linkobj` (see
[the SaC compiler](sac-compiler-integration.md#what-this-means-for-knapsac)).
So every call of `sac2c` that compiles, also with `-M` and with `-cc ccmod` or
`-cc ccprog`, and every [build script](#build-scripts) without `build-in`, runs
in a new **empty directory**,
which KnapSaC creates before the call and removes after it:

- `tmp/<entry>.cwd/` in the cache, for the entry that the call makes. A leftover
  from an interrupted run is removed before the entry is made (see
  [making an entry](central-cache.md#making-an-entry));
- `target/<target>/<profile>/work/<n>/` in the project, one for each call that runs at
  the same time. KnapSaC empties it before each module or executable, because an interrupted
  build can leave files in it. [`target/build.lock`](#the-project-lock) keeps
  other processes out.

The calls that ask `sac2c` about itself, `-V`, `-prsc` and `-C`, run in an
empty directory too: the first free `work/<n>/` of the command's first build,
so that they leave no directory of a build that the command does not make.
`sac2c -h <page>` runs in the current directory, because it only prints the
page.

The calls that compile a module's or an executable's [C files](#c-files) run in
the same directory as its own call, just before it, and leave their objects
there. `sac2c` then finds nothing in `.` but these objects, and other objects
of `linkobj` are found next to the source file.

### Paths

- **Every path is absolute,** so that the `rpath` of every program and module
  library is absolute too.
- **The project's directory must not contain whitespace or the characters that
  the [cache's location](central-cache.md#location) forbids,** because `sac2c`
  passes the directories in `target/` to the linker without quotes. KnapSaC
  refuses such a directory with an error that names the character. Path
  dependencies are built in the project's `target/`, so only the project's
  directory matters.

### One call per module

For a module `M` of a package, built in output directory `<out>`:

```text
sac2c -t <target> [-cppI <dir> …] [-D <macro> …] <options> [-Xp -I<inc> …] [-E <lib> …] -o <out> -T <dir1> -L <dir1> -T <dir2> -L <dir2> … <file>
```

`-Xp -I<inc>` comes only with [C files](#c-files), and `-E <lib>` only with
[libraries](#libraries) that build scripts make.

- **`-cppI <dir>`** are the package's
  [preprocessor include directories](configuration-file.md#preprocessor-include-directories),
  absolute, in their order, and **`-D <macro>`** the macros of its
  [features](configuration-file.md#features) in the build, sorted, each once.
  They come before `<options>`, so the preprocessor searches the package's own
  directories before those of a `-cppI` in the options. A macro that both
  define gets the definition of the options, and the preprocessor warns if
  they differ.

- **`<options>`** are the [options for `sac2c`](#options-for-sac2c), as given.
  The example below has none. `sac2c -M` gets them too, because `-D` changes
  what the preprocessor keeps. Options that
  [only change the output](sac2c-options.md#classes-of-options), such as `-v`
  or `-printstart`, are passed only for modules and executables in `target/`,
  because the output of a module in the cache is not shown.
- **`<out>`** is the new entry in `tmp/`, or
  `target/<target>/<profile>/modules/<package>/<M>/`. KnapSaC creates it first, because
  `sac2c` requires that it exists. The tree goes to `<out>/tree/`, and the
  module library to `<out>/<TARGET_ENV>/<SBI>/`.
- **`<dir1>`, `<dir2>`, …** are the build directories of every module that `M`
  uses, directly or indirectly, sorted by module name. Each is passed with both
  `-T` and `-L`, so that a module's tree and library come from the same build
  (see [the SaC compiler](sac-compiler-integration.md#how-sac2c-links)).
  Indirect modules are needed because `sac2c` loads the trees of the modules
  that a tree depends on, and links a program with all of them.
- **After the call,** KnapSaC checks that `sac2c` made the tree of `M`. If it
  did not, for example because the file declares another module, the build
  fails with an error that names the file.

An executable is built in the same way, with `-o target/<target>/<profile>/bin/<name>`
and its `main` file.

### C files

A package does not declare its C files. KnapSaC finds them from the objects of
`#pragma linkobj` in the `-M` result of each module and executable (see
[calling C](sac-compiler-integration.md#calling-c)), and compiles them with
`sac2c` before the module's or executable's own call.

- **An object `<path>.o` is made from `<path>.c`,** both relative to the
  directory of the SaC file, as `sac2c` looks up the object
  ([how `sac2c` finds objects](sac-compiler-integration.md#how-sac2c-finds-objects)).
  `<path>` may contain directories, such as `c/twiddle.o`. Only C files that the
  objects of a needed module or executable name are compiled, so a `linkobj`
  inside `#ifdef SAC_TARGET_cuda` counts only for that target.
- **For each object whose C file exists,** in the order of the `-M` result,
  unless the package's [build script](#build-scripts) made the object:

  ```text
  sac2c -t <target> <options> -Xp -I<inc1> -Xp -I<inc2> … -cc ccmod -o <cwd>/<path>.o <srcdir>/<path>.c
  ```

  `<cwd>` is the [working directory](#the-working-directory) of the module's
  call, and `<srcdir>` the directory of its SaC file. KnapSaC creates the
  directories of `<path>` in `<cwd>` first. An executable uses `ccprog`
  instead of `ccmod`. These are the commands that compile the C that `sac2c`
  generates for a module or a program, so the object gets the target's C
  compiler, its flags, `sacinterface.h` and `SAC_INT`. `ccrmod`, which the
  standard library uses, is made for `sac2c`'s runtime system.
- **The object is found first** when `sac2c` links the module library or the
  program, because `.` is the first place where `sac2c` looks. It is not kept:
  the module library or the program contains it, and a program that uses the
  module does not link it again. The `<path>.i` that `ccmod` leaves next to
  the object goes with the working directory. `sac2c -v3` notes
  `External object … picked from current directory`.
- **A C file that several modules name** is compiled once for each of them,
  because each module library contains its own copy of the object.
- **The include directories `<inc1>`, `<inc2>`, …** are those of the module
  or executable itself and of every module that it uses, directly or
  indirectly. A module's include directories are:
    1. the output directory of its package's build script, if it holds
       [headers](#what-a-build-script-makes);
    2. the directories of the C files that KnapSaC compiles for it, and of the
       objects with a relative path that are left to `sac2c` (see the errors
       below), in the order of their paths;
    3. the directory of its SaC file, if the `-M` result has an object or a
       library of `linkwith`, so that a header in the repository next to a
       checked-in `.o` or for a library is found.

  They come in the order of the modules' names, as for `-T` and `-L`, each
  directory once. They are passed with
  `-Xp -I<dir>` to the C files and to the module's or executable's own call,
  after the [options](#options-for-sac2c), because `sac2c` copies a module's
  `#pragma header` into everything that uses it
  ([what happens to the pragmas](sac-compiler-integration.md#what-happens-to-the-pragmas)).
  The file of a `#pragma header` is therefore found if it is next to one of
  the C files, objects or SaC files above. `sac2c -M` does not list headers, so
  this is the only place where KnapSaC can look for them.
- **`-I` comes before `sac2c`'s own include directory.** `sac2c` puts the
  flags of `-Xp` before those of the setting `SACINCLUDES`
  (`ReturnCppFlags` in `modules/cctools.c`), so a package's header with the
  name of one of `sac2c`'s would be included instead of it. This is an error
  (see below). A package's header with the name of one of the system's, such
  as `time.h`, also hides it, also for `#include <time.h>`. KnapSaC does not
  know the C compiler's own directories, so it does not check this.
- **The build key and the fingerprint need nothing new.** The C files and
  their headers are part of the commit in the cache, and of the
  [other files of the package](#fingerprints-what-changed-in-target) in
  `target/`. The C compiler and its flags are part of the output of
  `sac2c -prsc`, and the include directories follow from the `-M` results and
  the keys of the modules that are used.

These are errors, found with the [checks of the graph](#checks), before
anything is compiled. A [build script's output](#what-a-build-script-makes) is
only known after the script has run, so two kinds of checks wait for it, and
an error then fails only that module or executable:

- **The objects of a module or executable whose own package has a build
  script** are checked just before its call, because the script may make
  them. Those of a package without a script are checked before the build,
  also when it uses a package with one.
- **The headers** are checked before the build, with the include directories
  known then. When a script's output holds headers, the checks are made again
  just before the call of each module and executable that gets it as an
  include directory. They then report only the errors and warnings that
  involve a header of that output, so nothing found before the build is
  reported twice.

- **An object with neither a C file nor the object itself** next to the SaC file:

  ```text
  error: module Twiddle in package fft links twiddle.o, which is not there
    Neither src/twiddle.c nor src/twiddle.o exists.
    Add src/twiddle.c, or correct the #pragma linkobj in src/Twiddle.sac.
  ```

  An object that exists next to the SaC file and has no C file, such as one in
  the package's repository, is left to `sac2c`, which finds it there. An
  absolute path is left to `sac2c` too.
- **An object whose path contains `..` and whose C file exists,** because the
  object would be outside the working directory. The C file must be next to the
  SaC file or in a directory below it.
- **Two include directories of one package that contain a file with the same
  name ending in `.h`,** when both are include directories of one module or
  executable. Which one the C compiler includes would depend on the order, so
  the wrong header could be used without a message:

  ```text
  error: module Solve in package matrix gets two headers twiddle.h
    /home/me/matrix/src/twiddle.h
    /home/me/matrix/src/linalg/twiddle.h
    Rename one of them.
  ```

  If the two directories belong to two packages, this is a warning instead,
  printed before the call, because the user may own neither package. The C
  compiler takes the one that comes first:

  ```text
  warning: module Solve in package matrix gets two headers twiddle.h, and uses the first
    <cache>/src/fft-8c21d07e95a3b146/a4e17c3b…/src/twiddle.h (fft)
    /home/me/matrix/src/linalg/twiddle.h (matrix)
  ```

- **An include directory that contains a file with the name of one directly
  in `sac2c`'s include directories,** the directories of the `-I` flags in
  `SACINCLUDES` of `sac2c -prsc`, such as `sac.h`, which the generated C
  includes:

  ```text
  error: module Twiddle in package fft has a header sac.h, which hides that of sac2c
    <cache>/src/fft-8c21d07e95a3b146/a4e17c3b…/src/sac.h
    /usr/local/include/sac2c/sac.h
    Rename src/sac.h.
  ```

Only the files directly in each directory count, for these two checks. A file
counts if it is a regular file or a symbolic link to one.

A C file that fails to compile fails the module, as a failed call of `sac2c`
does (see [output and failures](#output-and-failures)). The C files get
neither the macros of the package's [features](configuration-file.md#features)
nor its preprocessor include directories. C flags of the package
itself, and an object made from several C files, need a
[build script](#build-scripts).

### Build scripts

A package can have a **build script**, a program that KnapSaC runs before it
builds the package's modules and executables, as Cargo runs `build.rs`. It is
named by `build` in [`[package]`](configuration-file.md#package):

```toml
[package]
name = "fft"
build = "build.sh"
```

```sh
#!/bin/sh
set -e
# "$@" is the command that compiles C for this build: <sac2c> -t <target> <options>
"$@" -Xp -DFFT_FAST -cc ccmod -o "$PWD/twiddle.o" "$KNAPSAC_PACKAGE_DIR/src/twiddle.c"
mv twiddle.o "$KNAPSAC_OUT_DIR/"
```

The script compiles in its [working directory](#how-it-runs) and moves only the
object into its output, because `-cc ccmod` leaves the preprocessed
`twiddle.i` next to the object, and the output of a package from the index or
from Git is kept in the cache.

#### How it runs

- **The first line chooses the program.** If it starts with `#!`, KnapSaC runs
  the program that it names, with at most one argument after it, on the
  script, as the system's kernel does, so `#!/usr/bin/env python3` works.
  Otherwise KnapSaC runs `sh <script>`. KnapSaC starts the program itself, so
  the script does not need to be executable.
- **Its arguments are the command that compiles C for this build**,
  `<sac2c> -t <target> <options>`, each as one argument: the path of
  [`sac2c`](#finding-sac2c) as KnapSaC found it, and the
  [options](#options-for-sac2c) without those that
  [only change the output](sac2c-options.md#classes-of-options). The script
  adds `-cc ccmod`, `-o` and a C file, and its objects get the same compiler
  and flags as the [C files](#c-files) that KnapSaC compiles. As separate
  arguments, options and paths need no quoting.
- **Its environment** is KnapSaC's own, with:

  | Variable | Value |
  |---|---|
  | `KNAPSAC_OUT_DIR` | The [output directory](#what-a-build-script-makes), absolute, empty when the script starts. |
  | `KNAPSAC_PACKAGE_DIR` | The package's directory, absolute. |
  | `KNAPSAC_PACKAGE` | The package's name. |
  | `KNAPSAC_TARGET` | The [target](#targets). |

  It gets nothing that the [build identity](#build-keys) does not cover, such
  as the name of the profile, the directories of other packages or the
  package's [features](configuration-file.md#features), because one entry in
  the cache serves every build with the same identity.
- **It runs in an empty directory,** the [working directory](#the-working-directory)
  of its call, or in the directory of `build-in` if the package gives one.
- **It must not change the package's files,** also not in `build-in`, and
  writes only in `KNAPSAC_OUT_DIR`. In the cache, the package's directory is a
  [source entry](central-cache.md#layout) that every build and project shares.
  In `target/`, the package's files are part of the
  [fingerprints](#fingerprints-what-changed-in-target), so a file that the
  script writes there would run it again in every build. KnapSaC therefore
  computes the other files of the package again after a script in `target/`
  has run, and fails the build if they changed:

  ```text
  error: the build script of utils changed files of the package
    build.sh must write only in KNAPSAC_OUT_DIR.
  ```

  In the cache, the source entry is [read-only](central-cache.md#layout), so a
  script that writes into it fails at once, with the error of the system in
  its output, as a [failed script](#what-a-build-script-prints-and-its-failures). Without this, a
  script could race with the same script of another target, which uses the
  same source entry at the same time.

#### Limits

- **A build script cannot make a SaC file, or a header that SaC code
  includes.** It runs after `sac2c -M`, which reads the SaC files and the
  headers that they include, because KnapSaC learns from `-M` which packages
  are needed. Generated SaC code is in
  [unplanned work](../dev/unplanned-work.md).
- **Its C files do not get the headers of dependencies.** The key of a script
  entry holds no versions of dependencies, so the script gets no include
  directories of other packages. A header that its C files need comes from the
  package itself or from the system.

#### When it runs

- **A package's script output is needed** when a module or executable that
  the build needs is in the package, or uses one of its modules, directly or
  indirectly. This also holds when all of them are up to date, because their
  calls and those of everything that uses them get the output's
  [headers](#what-a-build-script-makes) and [libraries](#libraries). A package
  of which nothing is needed does not run its script.
- **The script runs only when its output is missing:** a script entry that
  does not exist, or in `target/` an output directory whose fingerprint does
  not match or that does not exist. It runs once per package and build
  identity, before the first module or executable of the package that the
  build compiles. Each module and executable of the package waits for the
  script, and the script counts as one call for [`--jobs`](#in-parallel).
- **For a package from the index or from Git**, the output is an entry of its
  own in the cache, a **script entry**,
  `script/<package-key>/<commit>/<identity>/`, made like every other entry:
  in `tmp/<entry>`, with `tmp/<entry>.cwd` as the working directory, and
  renamed when the script succeeds (see
  [making an entry](central-cache.md#making-an-entry)). This also holds when
  the package's modules are built in `target/`, because they use a path
  dependency: the script does not see the dependencies. The build keys of the
  package's modules need nothing new, because they already contain the
  package key, the commit and the build identity. A process that needs a
  script entry that another one is making waits for it, and prints once
  `Waiting for another KnapSaC process that runs the build script of fft a4e17c3b…`,
  with the package's name and the first 8 digits of the commit.
- **For the project and its path dependencies**, the output is
  `target/<target>/<profile>/script/<package>/`, which KnapSaC empties before
  each run. Its fingerprint, in `fingerprints/script/<package>.toml`, is the
  SHA-256 of the build identity and of the
  [other files of the package](#fingerprints-what-changed-in-target), which
  include the script and leave out the SaC files of its modules and
  executables. The script runs again when the fingerprint changes. KnapSaC
  removes the fingerprint before the script runs, and writes it after the
  script succeeds. The fingerprints of the package's modules already contain
  the same files, so they need nothing new.

#### What a build script makes

`KNAPSAC_OUT_DIR` holds what the script makes: objects for `linkobj`, headers,
and [libraries](#libraries) for `linkwith`. In the cache it is `tmp/<entry>`
while the script runs, so the script must not write its own path into what it
makes.

- **The output is checked after the script has run,** before its entry is
  renamed or its fingerprint written. It may hold only regular files,
  directories and symbolic links with a relative path that stay inside the
  output and point to something. An absolute link, a link that leaves the
  output or points to nothing, and anything else, such as a FIFO or a socket,
  fail the script as a [failed script](#what-a-build-script-prints-and-its-failures)
  does, without its command line:

  ```text
  error: the build script of fft made a symbolic link that leaves its output
    lib/libfftw.so -> /usr/lib/libfftw3.so
    build.sh must make only regular files, directories and links inside KNAPSAC_OUT_DIR.
  ```

  A link may stay, because it points to the same place in `tmp/<entry>` and in
  the script entry. The checks below follow links: a link to a regular file
  counts as that file, and a link to a directory as that directory.
- **An object of `linkobj`, `<path>.o`,** of a module or executable whose
  package has a build script is found in the first of these that exists:
  1. `<out>/<path>.o` in the output directory. KnapSaC copies it into the
     [working directory](#the-working-directory) of the module's call, as
     `<cwd>/<path>.o`, where `sac2c` finds it first. A `<path>.c` next to the
     SaC file is then not compiled, so a build script can compile the
     package's own C files with flags of its own.
  2. `<srcdir>/<path>.c`, which KnapSaC compiles as for [C files](#c-files).
  3. `<srcdir>/<path>.o`, which is left to `sac2c`.

  `sac2c` has no option for another directory to look for objects in: it
  looks only in `.`, the directory of `-o`, that of the module library and
  that of the source file
  ([how `sac2c` finds objects](sac-compiler-integration.md#how-sac2c-finds-objects)),
  so KnapSaC copies the object into the only one of these that it controls. The
  copy goes with the working directory, and the output stays as it is. If
  `<out>/<path>.o` is a link, the copy is a regular file with the contents of
  the file that it points to. An
  object whose path contains `..` and that the output holds is an error, as for
  a C file.
- **If none exists**, the module fails just before its call, with the error for
  an object that is [not there](#c-files), which also names the script:

  ```text
  error: module Twiddle in package fft links twiddle.o, which is not there
    Neither src/twiddle.c nor src/twiddle.o exists, and build.sh did not make twiddle.o.
    Add src/twiddle.c, or correct the #pragma linkobj in src/Twiddle.sac.
  ```

- **Headers:** if the output directory holds a file ending in `.h` directly in
  it, a regular file or a link to one, it is an [include directory](#c-files) of every module and executable of
  the package, and so of everything that uses them. The check for two headers
  with the same name counts it.

#### Libraries

A package's own C library, for a `#pragma linkwith "<name>"`, is made only by
its build script, as `lib<name>.a`, `lib<name>.so` or `lib<name>.dylib`
directly in `KNAPSAC_OUT_DIR`, a regular file or a link to one, such as
`libfftw.so -> libfftw.so.3`. KnapSaC does not compile a library from C
files itself: `linkwith` mostly names a library of the system, such as `m`,
which KnapSaC cannot tell from one of the package, and a library from one C
file is what `linkobj` already does.

- **Static or shared is the script's choice.** KnapSaC only passes the
  directory, and the linker takes `-l<name>` as it finds it.
    - **A static library** needs nothing at run time. It is linked into the
      module library, which is a shared library, so its objects must be
      position-independent, as those of `"$@" -cc ccmod` are. It is linked
      again into every program that uses the module, because `sac2c` passes
      `-l<name>` to them too
      ([what happens to the pragmas](sac-compiler-integration.md#what-happens-to-the-pragmas)).
      A C library with state of its own may then have two copies of it, one
      in the program and one in the module library, which on macOS stay
      apart. This is the simplest choice for most packages.
    - **A shared library** is found at run time through the `rpath`, in the
      output directory, which must therefore stay while a program uses it
      (see [removing entries](central-cache.md#removing-entries)). It must not
      contain the path where it was made: on macOS, its install name is
      `@rpath/lib<name>.dylib`, and a library that loads another one of the
      output finds it through `$ORIGIN` or `@loader_path`.
- **The output directory is passed with `-E <out>`** when it holds such a
  library: to the calls of the package's modules and executables, and of every
  module and executable that uses them, directly or indirectly, and of
  [`knapsac debug`](#knapsac-debug). The directories come in the order of the
  modules' names, as for `-T` and `-L`, each once, after the `-Xp -I` of the
  [C files](#c-files). The calls that compile C files get none, because they
  do not link. `sac2c` adds `-Wl,-rpath,<out>` for each, so a program and a
  module library find a shared library there at run time
  ([how the linker finds libraries](sac-compiler-integration.md#how-the-linker-finds-libraries)).
  A script entry is renamed before any module uses it, so `-E` never points
  into `tmp/`.
- **The build key and the fingerprint need nothing new.** The path of a
  script entry follows from the package key, the commit and the build
  identity, which the keys of the package's modules contain. In `target/`, a
  script runs again only when the other files of its package change, and
  these are part of the fingerprints of its modules, and so of everything that
  uses them.
- **Two directories of one call with a library of the same `<name>`** are an
  error, whatever the extensions, as for [headers](#c-files). The linker would
  take the first one without a message:

  ```text
  error: module Solve in package matrix gets two libraries fftw
    <cache>/script/fft-8c21d07e95a3b146/a4e17c3b…/0e4b7d9a1c2f3e58/libfftw.a (fft)
    /home/me/matrix/target/seq/default/script/utils/libfftw.so (utils)
    Rename one of them.
  ```

  It is checked just before the call, after the scripts have run.
- **A library that is not there is not checked.** KnapSaC does not know the
  linker's own directories, so it leaves `-l<name>` to the linker, whose error
  is that of a failed call. Neither is a library of a package that hides one of
  the system with the same name, such as `libm.a`.

#### What a build script prints, and its failures

KnapSaC prints a line before the script runs, with the package and the path of
`build`, in the same form as the `Compiling` lines (see
[output and failures](#output-and-failures)):

```text
Building fft 0.3.2 (build.sh)
```

With `--verbose`, it also prints the script's command line and the variables
of the table, as it prints `Running <command line>` for each call of `sac2c`.

Its standard output and standard error are collected and shown as one block,
for the project and its path dependencies only, as the output of `sac2c`. If
the script exits with a code other than 0, or a signal stops it, it fails as a
failed call of `sac2c` does: KnapSaC prints its command line, its working
directory, the variables of the table and its output, and stops with the error
`` `<command line>` failed with exit code <n> `` or
`` `<command line>` was killed by signal <n> (<NAME>) ``. It makes no entry and
writes no fingerprint. Every module of the package then fails with it.

#### Running code of dependencies

A build script runs the code of a dependency with the user's rights, on every
machine that builds a package that depends on it, as in Cargo. KnapSaC does not
restrict it and does not ask first. `sac2c` itself only runs the C
preprocessor and the C compiler on a package's files, so a build script is the
only way in which a dependency runs code of its own when it is built.

Without [`real-directories`](file-access.md#sac2c-and-the-programs-that-are-run),
KnapSaC checks the paths that it gives the script, but not what the script
does, as for `sac2c`. Tests only run build scripts whose source is pinned in
KnapSaC's repository, their own or a submodule's in `vendor/` (see
[restricted file access](file-access.md#sac2c-and-the-programs-that-are-run)).

### In parallel

- **`--jobs <n>`** runs up to `n` calls of `sac2c` and
  [build scripts](#build-scripts) at once. A module starts when every module
  that it uses is built, and its package's build script has run.
- **The default is 1**, or `jobs` in the [settings file](#the-settings-file).
  `sac2c` uses a lot of memory, and several calls at once can exhaust it, so
  KnapSaC does not take the number of processors.
- **Two processes that need the same module in the cache** wait for each
  other through the lock of its entry (see
  [the central cache](central-cache.md#using-the-cache-at-the-same-time)).

### Output and failures

For each module that is compiled, KnapSaC prints a line, and at the end how long
the build took. With [several builds](#several-builds-in-one-command), each line
also names the target, and the profile if there is one, as in
`Compiling Fft (fft 0.3.2) [mt_pth]` or `Compiling Fft (fft 0.3.2) [seq, release]`,
and there is one `Finished` line per build, such as
`Finished target seq, profile release in 52.3s`.

```text
Compiling Twiddle (fft 0.3.2)
Compiling Fft (fft 0.3.2)
Compiling Utils (utils, ../utils)
Compiling Matrix (matrix)
Compiling Solve (matrix)
Compiling bench (matrix)
Finished target seq in 48.1s
```

- **The output of each call** is collected and printed as one block after the
  call, so that the output of calls at the same time does not mix.
- **The output of `sac2c` that is not an error,** such as warnings, or the
  program printed by `-printstart`, is shown for the project and its path
  dependencies, and not for modules in the cache, as in Cargo.
- **Options that only change the output appear only when a module is
  compiled.** They are not part of the fingerprint, so adding `-printstart`
  compiles nothing again. To see the output for a module that is up to date,
  use [`knapsac debug`](#knapsac-debug), or `knapsac clean` first.
- **When a call fails**, also one that compiles a [C file](#c-files), KnapSaC
  starts no new calls, and waits for the calls that are running. It then prints the failed call, with its full command line
  and output, and stops with an error. The error says
  `` `<command line>` failed with exit code <n> ``, or
  `` `<command line>` was killed by signal <n> (<NAME>) ``, as
  [`knapsac run`](command-line-interface.md#exit-codes) names signals. A call
  that succeeds but makes no tree of its module fails too, with its output
  printed in the same way. The failed module's entry is not created
  (see [making an entry](central-cache.md#making-an-entry)), and in `target/`
  it has no fingerprint.
- **The use of every build entry** that the project needs is recorded in its
  `.compiled` file, and that of every source entry in its `.used` file (see
  [the central cache](central-cache.md#layout)), also when nothing is compiled.

## An example

The project `matrix` is in `/home/me/matrix`, and the cache in
`/home/me/.cache/knapsac`:

```toml
# /home/me/matrix/KnapSaC.toml
[package]
name = "matrix"

[library]
dirs = "src/linalg"           # Matrix.sac, and Solve.sac in solve/

[[executable]]
name = "bench"
main = "src/bench.sac"

[dependencies]
fft = "0.3"                   # locked at 0.3.2: Fft.sac, Twiddle.sac, Plot.sac and twiddle.c in src/
utils = { relative-path = "../utils" }   # Utils.sac in src/
```

```mermaid
flowchart LR
    bench --> Solve --> Matrix
    bench --> StdIO["StdIO (standard library)"]
    Matrix --> Fft --> Twiddle
    Matrix --> Utils
```

`Plot` is used by nothing, so it is not built. `fft` comes from the index, so
`Twiddle` and `Fft` are built in the cache. `Utils` comes from a path, and
`Matrix`, `Solve` and `bench` belong to the project, so they are built in
`target/`. `StdIO` is found by `sac2c` itself. `Solve` is in a subdirectory,
but its name is still just `Solve`, and so is its directory in
`modules/matrix/` (see [the configuration file](configuration-file.md#library)).

In the calls below, `<cache>` is `/home/me/.cache/knapsac`, `<p>` is
`/home/me/matrix`, `<fft>` is `build/fft-8c21d07e95a3b146`, and `<src>` is
`<cache>/src/fft-8c21d07e95a3b146/a4e17c3b90d25f68e1b7c4a09d3f62e85b1c7a40/src`.
KnapSaC writes all of them out in full.

`knapsac build -t seq` first asks `sac2c` about itself, in an empty
directory:

```text
sac2c -V
sac2c -t seq -prsc
sac2c -t seq -C TREE_OUTPUTDIR      (and TREEPATH, TARGET_ENV, SBI, VARIANT and TREE_DLLEXT)
```

Then it makes the scan entry of `fft`, with one call per module of the package,
in `<cache>/tmp/scan/fft-8c21d07e95a3b146/a4e17c3b…/0d4e8a2c6f1b3957.toml.cwd/`:

```text
sac2c -t seq -M <src>/Fft.sac
sac2c -t seq -M <src>/Plot.sac
sac2c -t seq -M <src>/Twiddle.sac
```

and the `-M` results of the project and of `utils`, in
`<p>/target/seq/default/work/1/`:

```text
sac2c -t seq -M <p>/src/linalg/Matrix.sac
sac2c -t seq -M <p>/src/linalg/solve/Solve.sac
sac2c -t seq -M <p>/src/bench.sac
sac2c -t seq -M /home/me/utils/src/Utils.sac
```

Then it builds the modules. `Twiddle` has `#pragma linkobj "twiddle.o"` and
`#pragma header "twiddle.h"`, and `fft` has `twiddle.c` and `twiddle.h` in
`src/`, so `Twiddle` is built with its [C file](#c-files), in
`<cache>/tmp/<fft>/Twiddle/a41c09e7d2f35b80.cwd/`:

```text
sac2c -t seq -Xp -I<src> -cc ccmod -o <cache>/tmp/<fft>/Twiddle/a41c09e7d2f35b80.cwd/twiddle.o <src>/twiddle.c
sac2c -t seq -Xp -I<src> -o <cache>/tmp/<fft>/Twiddle/a41c09e7d2f35b80 <src>/Twiddle.sac
```

Every module and program that uses `Twiddle`, directly or indirectly, gets
`-Xp -I<src>` too, so that the `twiddle.h` that `sac2c` copies into its
generated C is found.

`Fft`, in `<cache>/tmp/<fft>/Fft/6be2f0d83c1a9457.cwd/`:

```text
sac2c -t seq -Xp -I<src> -o <cache>/tmp/<fft>/Fft/6be2f0d83c1a9457
      -T <cache>/<fft>/Twiddle/a41c09e7d2f35b80 -L <cache>/<fft>/Twiddle/a41c09e7d2f35b80
      <src>/Fft.sac
```

`Utils`, `Matrix`, `Solve` and `bench`, in `<p>/target/seq/default/work/1/`:

```text
sac2c -t seq -o <p>/target/seq/default/modules/utils/Utils /home/me/utils/src/Utils.sac

sac2c -t seq -Xp -I<src> -o <p>/target/seq/default/modules/matrix/Matrix
      -T <cache>/<fft>/Fft/6be2f0d83c1a9457 -L <cache>/<fft>/Fft/6be2f0d83c1a9457
      -T <cache>/<fft>/Twiddle/a41c09e7d2f35b80 -L <cache>/<fft>/Twiddle/a41c09e7d2f35b80
      -T <p>/target/seq/default/modules/utils/Utils -L <p>/target/seq/default/modules/utils/Utils
      <p>/src/linalg/Matrix.sac

sac2c -t seq -Xp -I<src> -o <p>/target/seq/default/modules/matrix/Solve
      -T <cache>/<fft>/Fft/6be2f0d83c1a9457 -L <cache>/<fft>/Fft/6be2f0d83c1a9457
      -T <p>/target/seq/default/modules/matrix/Matrix -L <p>/target/seq/default/modules/matrix/Matrix
      -T <cache>/<fft>/Twiddle/a41c09e7d2f35b80 -L <cache>/<fft>/Twiddle/a41c09e7d2f35b80
      -T <p>/target/seq/default/modules/utils/Utils -L <p>/target/seq/default/modules/utils/Utils
      <p>/src/linalg/solve/Solve.sac

sac2c -t seq -Xp -I<src> -o <p>/target/seq/default/bin/bench
      -T <cache>/<fft>/Fft/6be2f0d83c1a9457 -L <cache>/<fft>/Fft/6be2f0d83c1a9457
      -T <p>/target/seq/default/modules/matrix/Matrix -L <p>/target/seq/default/modules/matrix/Matrix
      -T <p>/target/seq/default/modules/matrix/Solve -L <p>/target/seq/default/modules/matrix/Solve
      -T <cache>/<fft>/Twiddle/a41c09e7d2f35b80 -L <cache>/<fft>/Twiddle/a41c09e7d2f35b80
      -T <p>/target/seq/default/modules/utils/Utils -L <p>/target/seq/default/modules/utils/Utils
      <p>/src/bench.sac
```

Each command is one line; it is broken here to fit. After a change to
`/home/me/utils/src/Utils.sac`, the next build compiles `Utils`, `Matrix`,
`Solve` and `bench` again, and nothing in the cache.

## Running programs

A program finds its module libraries at run time through its `rpath`, which
holds the absolute directories of every module that it uses: build entries in
the cache, and directories in `target/` (see
[the SaC compiler](sac-compiler-integration.md#how-sac2c-links)).

- **KnapSaC copies no libraries,** and `knapsac run` sets no
  `LD_LIBRARY_PATH`.
- **If a build entry was removed** from the cache, the program does not start
  when it is run directly, until `knapsac build` or `knapsac run` builds the
  entry again (see
  [the central cache](central-cache.md#everything-that-is-missing-is-made-again)).
- **A command that bundles an executable** with its libraries is in
  [unplanned work](../dev/unplanned-work.md#later-features).

## `knapsac build`

```text
knapsac build [-t <name>]… [<sac2c option>…] [--profile <name>] [--features <names>]… [--no-default-features] [--debug] [--jobs <n>] [--locked]
```

Builds every module of the project's library and every executable, with what
they need, as described above. The options may be given in any order (see
[the command line](sac2c-options.md#the-command-line)).

| Option | Meaning |
|---|---|
| `-t <name>` | A [target](#targets). It can be given several times, to build several targets at once. `-target <name>` is the same. |
| Other options with one dash | [Options for `sac2c`](sac2c-options.md). |
| `--profile <name>` | The [profile](sac2c-options.md#profiles) for the library and every executable. `default` means no profile. |
| `--features <names>` | [Features](configuration-file.md#features) of the project to turn on, separated by commas, such as `--features ext,fulltypes`. Spaces around a name are removed. It can be given several times, and a name given twice counts once. An empty name and `default` are errors. Each name is checked against the project's `[features]`. |
| `--no-default-features` | Turn off the project's default features, unless a dependency on the project asks for them. |
| `--debug` | Allow `sac2c`'s [debug options](sac2c-options.md#classes-of-options), `-d` and `-#`. |
| `--jobs <n>` | Run up to `n` calls of `sac2c` [at once](#in-parallel). The default is 1. |
| `--locked` | Fail instead of changing the lock file (see [versions](versions-and-lock-file.md#when-the-lock-file-changes)). |
| `-h`, `--help` | KnapSaC's [help](sac2c-options.md#help). `-h <page>` shows a page of `sac2c`'s help. |

## `knapsac run`

```text
knapsac run [<executable>] [-t <name>] [<sac2c option>…] [--profile <name>] [--features <names>]… [--no-default-features] [--debug] [--jobs <n>] [--locked] [-- <argument>…]
```

Builds one executable, with only what it needs, and runs it.

- **`<executable>`** is the name of one of the project's executables. It may be
  left out if the project has exactly one. Otherwise the error lists the names.
- **The program runs in the current directory,** with the arguments after
  `--`, and the same standard input, output and error as KnapSaC.
- **KnapSaC releases its locks before the program starts,** so that other
  commands do not wait for the program (see
  [the project lock](#the-project-lock)).
- **KnapSaC exits with the program's exit code.** A program that is killed by
  a signal gives `128 + n` (see
  [exit codes](command-line-interface.md#exit-codes)).
- **The use of the build entries and script entries** is recorded in their
  `.ran` files (see [the central cache](central-cache.md#layout)).

The options are those of `knapsac build`, except that `-t` is given at most
once. The executable is built with its own profile, unless `--profile` is
given.

## `knapsac debug`

```text
knapsac debug [<unit>] [-t <name>] [<sac2c option>…] [--profile <name>] [--features <names>]… [--no-default-features] [--jobs <n>] [--locked] [--command-only]
```

Makes one call of `sac2c` on one module or program, with any option that
`sac2c` knows, to debug `sac2c` itself. It does not expect a complete build.

- **`<unit>`** is a module of the project, an executable of the project, or a
  module of any package of the build, written `<package>/<Module>`, such as
  `fft/Twiddle`. It may be left out if the project has exactly one executable.
  `<package>/<Module>` always means a module, also for the project's own
  package, and `exec/<name>` always means an executable of the project. `exec`
  is [not a package name](configuration-file.md#general-rules), so the two
  never clash. A name without `/` that is both an executable and a module of
  the project is an error:

  ```text
  error: bench is both an executable and a module of matrix
    For the executable, use `knapsac debug exec/bench`.
    For the module, use `knapsac debug matrix/bench`.
  ```
- **First, everything that `<unit>` uses is built,** as by `knapsac build`, with
  the profile of `--profile`, or else that of the executable, or else none.
  This includes the [build script](#build-scripts) of `<unit>`'s package.
  The options of `sac2c` on the command line are not used for this. The
  profile is checked as by `knapsac build` without `--debug`, so a debug option
  of `sac2c` in it is refused:

  ```text
  error: [profile.dbg] in KnapSaC.toml: -d exists only in a debug build of sac2c, so knapsac debug does not accept it in a profile: what the unit uses is built as knapsac build builds it, without --debug
    To pass it only to the call on the unit, use `knapsac debug <unit> -d …`.
  ```
- **Then KnapSaC calls `sac2c` on `<unit>`'s file** with `-t <target>`, the
  `-T` and `-L` of the modules that it uses, the `-cppI` and `-D` of its
  package as in the [call of a build](#one-call-per-module), the profile's
  options, the options on the command line, and then, as in the [call of a
  build](#one-call-per-module), the `-Xp -I` of the
  [include directories](#c-files) and the `-E` of its
  [libraries](#libraries). Its C files are compiled first, and the objects of its
  build script copied, with the profile's options, into
  the directory where the call runs, where `sac2c` finds them whatever `-o` is. Every option of the table is allowed except
  `-install` and `-I` (see [the classes](sac2c-options.md#classes-of-options)),
  including those that `knapsac build` refuses, and the debug options without
  `--debug`. KnapSaC passes `-o` only if the command line has none, because
  `sac2c` stops when `-o` is given twice. `-T` and `-L` on the command line
  come after KnapSaC's.
- **The call runs in `target/<target>/<profile>/debug/<unit>/`,** with
  `<unit>` in its full form, `<package>/<Module>` or `exec/<name>`, so that a
  module and an executable with the same name get different directories. KnapSaC
  empties it before the call and keeps it afterwards. The default `-o` also points
  there, so the C files of `-c`, the files that `-d nocleanup` keeps, and the
  output can be looked at. KnapSaC prints the full command line and the
  directory.
- **`--command-only`** builds what `<unit>` uses and `<unit>`'s objects, and
  prints the command line and the directory, without calling `sac2c` on
  `<unit>`, so that it can be run by hand, for example in a debugger. The
  directory then holds only these objects, with the `.i` files and the
  subdirectories of their paths that `ccmod` and `ccprog` leave. The call
  by hand holds no [lock](#the-project-lock).
- **The result is never used.** It gets no fingerprint and no build entry, and
  `knapsac build` ignores `debug/`. KnapSaC exits with `sac2c`'s exit code, and
  adds no error of its own when `sac2c` fails or stops early.

The other options are those of `knapsac run`, except `--debug`.

## The settings file

Settings of the user, not of a project, are in a TOML file:

| Platform | Default |
|---|---|
| Linux | `$XDG_CONFIG_HOME/knapsac/settings.toml`, or `~/.config/knapsac/settings.toml` if `XDG_CONFIG_HOME` is not set or not absolute |
| macOS | `~/Library/Application Support/knapsac/settings.toml` |

```toml
jobs = 2
target = "mt_pth"
```

| Field | Meaning |
|---|---|
| `jobs` | The default for `--jobs`. |
| `target` | The default for `-t`. |
| `index_connect_timeout` | The seconds to wait for a connection to the [package index](package-index.md#downloading-it), 10 by default. |
| `index_timeout` | The seconds that the whole download of the package index may take, 60 by default. |

- **The timeouts** are whole numbers greater than 0.

- **The environment variable `KNAPSAC_SETTINGS`** gives another file. It must
  be an absolute path.
- **A missing file** means the defaults. Unknown fields are errors, as in
  `KnapSaC.toml`.
- **Options on the command line** take precedence over the file.
- **The library takes the settings from its caller.** Only the program reads
  the file, as for [the cache's location](central-cache.md#location).

## Not chosen

- **Building whole packages.** Unused modules would be built too, and packages
  that depend on each other in a cycle could not be built one after the other.
- **One build entry per package**, filled with the modules that are needed.
  An entry would then change after it was made.
- **Times of change** to detect changes in `target/`, as `make` does. A
  restored file or a switch of Git branch would rebuild too much, and an old
  file copied in would not rebuild at all.
- **Copying the module libraries into `target/`.** The `rpath` still points to
  the cache, and a bundle command serves this better.
- **The number of processors as the default for `--jobs`.** `sac2c` can use so much
  memory that a few calls at once exhaust the machine.
- **Declaring the C files in `KnapSaC.toml`,** with their flags and include
  directories. The `linkobj` pragmas already name the objects, and a list would
  have to be kept in step with them. Flags for a package's own C files may come
  back as an optional table, if build scripts turn out to be too heavy for them.
- **Keeping the objects in the build directory of `-o`,** where `sac2c` looks
  second. For an executable this is `bin/`, which all executables share, and
  nothing needs the objects after the link.
- **Compiling a package's C files once, in an entry of their own,** and placing
  them with every module that names them. This needs another entry and copies
  or links, to save compiling a C file that several modules name.
- **Running `sac2c` in the project's directory.** A `tree/` directory or an
  object there would be found before the right one.
- **A build script written in SaC,** as Cargo's `build.rs` is written in Rust.
  SaC has little support for running programs and handling files, and the
  script would need a build of its own first.
- **Running a build script in the package's directory by default,** as Cargo
  does. In the cache that directory is a source entry that every build shares,
  and in `target/` every file that the script writes there changes the
  fingerprints. `build-in` gives a script a directory to run in when it needs
  one.
- **Passing the include directories with `-Xp -iquote<dir>`** instead of
  `-Xp -I<dir>`, so that a package's `time.h` does not hide the system's
  `<time.h>`. It does not protect `sac2c`'s own headers, because the generated
  C includes `"sac.h"` with quotes, which `-iquote` directories serve first.
  For target `cuda`, `sac2c` passes `-Xp` to `nvcc`, whose documentation
  names `-I` and `-isystem` but not `-iquote`. It may come back for the other
  targets (see [unplanned work](../dev/unplanned-work.md)).
- **Passing the objects of a build script to `sac2c` where they are.** `sac2c`
  has no option for a directory of objects, and a `linkobj` with an absolute
  path would tie the package to one machine.
- **Asking before a dependency's build script runs,** or a list of packages
  that may run one. Cargo does neither, and a build cannot go on without the
  script.
- **A `target/` in each package's directory,** with everything that the
  package builds. A package in the cache is a source entry that never changes,
  and a path dependency's builds depend on the project that uses it, through
  the locked versions, the options and the profiles, so two projects that share
  it would overwrite each other's builds.
