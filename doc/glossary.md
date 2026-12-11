# Glossary

The terms that the documents use, each in a line or two, with a link to where
it is defined. The terms are grouped by topic, mostly in the order of the
design pages. A new term goes here, in the section of its topic, when a design
brings it.

## Concepts

- **Module**: a SaC file that starts with `module` or `class`. `sac2c` knows a
  module only by its name, one identifier without nesting, which is also the
  name of its file ([overview](design/README.md#concepts),
  [the library](design/configuration-file.md#library)).
- **Program**: a SaC file that is not a module, built into an executable
  ([overview](design/README.md#concepts)).
- **Package**: a directory with a `KnapSaC.toml`, in a Git repository or on
  this machine. It contains a library, executables or both, and depends on other
  packages ([overview](design/README.md#concepts)).
- **Library**: the modules of a package, from the files and directories listed
  in `[library]`. A package has at most one. A dependency gives the package's
  library
  ([the configuration file](design/configuration-file.md#library)).
- **Executable**: a program of a package, declared with `[[executable]]`
  ([the configuration file](design/configuration-file.md#executable)).
- **Project**: the package that a developer works on, in its own directory.
  Every project is a package ([overview](design/README.md#concepts)).
- **Developer, maintainer**: the developer uses packages; the maintainer
  supplies one. One person can be both ([overview](design/README.md#concepts)).

## The SaC compiler

- **`sac2c`**: the SaC compiler
  ([the SaC compiler](design/sac-compiler-integration.md)).
- **`sac2crc`**: `sac2c`'s configuration, in which it finds modules such as the
  standard library. These modules keep working without being declared
  ([the SaC compiler](design/sac-compiler-integration.md#the-configuration-sac2crc)).
- **`KNAPSAC_SAC2C`**: the environment variable that gives the `sac2c` to use,
  unless the global option `--sac2c` is given
  ([building and running](design/building-and-running.md#finding-sac2c)).
- **Tree, module library**: the two files of a built module. `sac2c` loads the
  tree when it compiles code that uses the module, and the linker links the
  module library into programs
  ([the SaC compiler](design/sac-compiler-integration.md#modules-and-programs)).
- **Search path**: the directories in which `sac2c` looks for trees or module
  libraries, in order. KnapSaC adds directories with `-T` and `-L`
  ([the SaC compiler](design/sac-compiler-integration.md#the-search-order)).
- **External function, external type**: a SaC declaration without a body that
  stands for C code, with pragmas such as `linkobj`, `linkwith` and `header`
  that say where the C code is. This is SaC's FFI, its foreign function
  interface
  ([the SaC compiler](design/sac-compiler-integration.md#calling-c)).
- **Central repository**: where `sac2c -install` writes modules, given by
  `TREE_OUTPUTDIR` and `LIB_OUTPUTDIR`. KnapSaC does not write there
  ([the SaC compiler](design/sac-compiler-integration.md#the-configuration-sac2crc)).
- **Compiler's own modules**: the prelude and the module for run-time errors,
  which `sac2c` loads for every program
  ([the SaC compiler](design/sac-compiler-integration.md#the-compilers-own-modules)).
- **Target**: a backend or variant of `sac2c`, such as `seq`, `seq_checks` or
  `mt_pth`, chosen with `-t`. All modules of a build use the same target
  ([the SaC compiler](design/sac-compiler-integration.md#targets)).

## Options for `sac2c`

- **Profile**: a named list of options for `sac2c` in the project's
  `KnapSaC.toml`, chosen with `--profile` or by an executable's `profile`
  ([options for `sac2c`](design/sac2c-options.md#profiles)).
- **Table of options**: the list of `sac2c`'s options, with their kinds and
  classes, that KnapSaC's build takes from `sac2c`'s source code
  ([options for `sac2c`](design/sac2c-options.md#the-table)).
- **Debug option**: an option of `sac2c` that exists only in a debug build of
  `sac2c`, `-d` and `-#`, allowed with `--debug`
  ([options for `sac2c`](design/sac2c-options.md#classes-of-options)).
- **Output-only option**: an option of `sac2c` that changes only what it
  prints, such as `-v` or `-printstart`. It is left out of build keys and
  fingerprints, and passed only for modules in `target/`
  ([options for `sac2c`](design/sac2c-options.md#classes-of-options)).

## The configuration file

- **`KnapSaC.toml`**: the configuration file, written by people. It declares a
  package and its dependencies
  ([the configuration file](design/configuration-file.md)).
- **Manifest**: `KnapSaC.toml`, the file that declares a package, as in a
  manifest entry of the central cache. The module `knapsac::manifest` reads it,
  and also `KnapSaC.lock`
  ([the configuration file](design/configuration-file.md),
  [the modules](dev/conventions.md#the-modules)).
- **Git and path dependencies**: dependencies given with `git = "…"`, or with
  `relative-path = "…"` or `absolute-path = "…"`, instead of through the
  package index. A Git dependency gives a version, a `branch` or a `rev`
  ([the configuration file](design/configuration-file.md#dependencies)).
- **Feature, default features**: a named set of macros in `[features]` of
  `KnapSaC.toml`, which KnapSaC defines with `-D` for the package's own SaC
  files when the feature is on. A dependency chooses features with
  `features = [...]` and `default-features = false`, and the project with
  `--features` and `--no-default-features`. A package's features in a build
  are the union of what every declaration asks for
  ([the configuration file](design/configuration-file.md#features)).
- **Preprocessor include directories**: the directories of `cpp-include` in
  `[package]`, which KnapSaC passes with `-cppI` to the calls of `sac2c` on
  the package's own SaC files. Not the same as the include directories of
  `-Xp -I`, which are for C
  ([the configuration file](design/configuration-file.md#preprocessor-include-directories)).
- **`[packages]`**: the table in the root `KnapSaC.toml` of a repository that
  lists the directories of its packages, at each commit
  ([the configuration file](design/configuration-file.md#packages)).

## Versions and the lock file

- **`KnapSaC.lock`**: the lock file, written by KnapSaC. It stores the exact
  version and commit of every package in a build
  ([versions and the lock file](design/versions-and-lock-file.md)).
- **Version**: a Git tag such as `v1.2.3`, or `fft2d-v1.2.3` for one package of a
  repository with several
  ([versions and the lock file](design/versions-and-lock-file.md#versions-are-tags)).
- **Pre-release version**: a version such as `1.3.0-beta.1`, which only a
  requirement that names a pre-release chooses
  ([versions and the lock file](design/versions-and-lock-file.md#version-requirements)).
- **Version requirement**: which versions of a dependency are allowed, with
  Cargo's meaning: `"1.2"` means `^1.2`, and `=` gives an exact version
  ([versions and the lock file](design/versions-and-lock-file.md#version-requirements)).
- **Conflict**: a build in which no version fits all requirements, a package
  has two sources, or two packages have a module with the same name
  ([versions and the lock file](design/versions-and-lock-file.md#conflicts)).

## The package index

- **Package index**: one file on the SaC website, `index.toml`, that lists
  packages and the locations of their Git repositories. A package from the
  index is identified by its name, not by its URL
  ([the package index](design/package-index.md)).
- **`KNAPSAC_INDEX`**: the environment variable that gives another location for
  the package index, a URL or a file. Without `real-directories` it is
  required by commands that need the index, and must be a file
  ([the package index](design/package-index.md#its-location)).

## The central cache

- **Central cache**: one place on the machine that holds the source code and
  the builds of dependencies, so that every project can reuse them
  ([the central cache](design/central-cache.md)).
- **`KNAPSAC_HOME`**: the environment variable that gives the location of the
  central cache ([the central cache](design/central-cache.md#location)).
- **Normalized URL, scp-like URL**: the normalized URL is the form of a
  repository's URL from which the cache's keys are computed. An scp-like URL
  is the short form of an SSH URL that Git accepts, `[<user>@]<host>:<path>`,
  such as `git@github.com:sac/fft.git`
  ([the central cache](design/central-cache.md#urls)).
- **Source entry, build entry, manifest entry, scan entry, script entry**: the kinds of
  entries in the central cache. A source entry holds the files of a repository
  at one commit, a build entry one build of one module, a manifest entry only
  the `KnapSaC.toml` files of a repository at one commit, and a scan entry the
  modules that each module of a package uses, the objects that it links and
  its libraries,
  and a script entry the output of a package's build script. An entry is only visible when it
  is complete ([the central cache](design/central-cache.md#layout)).
- **Use files**: the files next to the entries in the central cache that record
  their last use: `.used` for a source entry, `.compiled` and `.ran` for a
  build entry or a script entry. `knapsac cache list` and `knapsac cache clean` read them
  ([the central cache](design/central-cache.md#layout)).
- **Build key, build identity**: the hash that identifies a build entry, from
  the source code, the module, the build identity and the keys of the modules
  that it uses. The build identity is the part that does not depend on the
  module: the format of the builds, the target, the options, the version and
  configuration of `sac2c`, and the trees that `sac2c` finds. The macros of
  the package's features are in the key, but not in the identity
  ([building](design/building-and-running.md#build-keys)).
- **Scan key**: the hash that names a scan entry, from the build identity,
  the macros of the package's features and its preprocessor include
  directories ([building](design/building-and-running.md#the-module-graph)).

## Building

- **Build**: everything that one command builds for one target with one
  profile. One command can make several builds
  ([building](design/building-and-running.md#several-builds-in-one-command)).
- **Build directory**: `target/` in the project's directory, where the modules
  of the project and its path dependencies and the executables are built
  ([building](design/building-and-running.md#in-target)).
- **Project lock**: `target/build.lock`, which keeps two KnapSaC commands in
  one project apart, so that only one at a time reads and writes
  `KnapSaC.lock` and builds in `target/`
  ([building](design/building-and-running.md#the-project-lock)).
- **Module graph**: which modules each module and program of a build uses,
  from `sac2c -M`. KnapSaC builds modules in its order
  ([building](design/building-and-running.md#the-module-graph)).
- **C file**: a file `<path>.c` next to a module or program whose
  `#pragma linkobj "<path>.o"` names its object. KnapSaC compiles it with
  `sac2c -cc` before the module or program
  ([building](design/building-and-running.md#c-files)).
- **Build script**: a program in a package, named by `build` in
  `[package]`, that KnapSaC runs before it builds the package's modules, and
  that can make objects and headers for them, and libraries for `linkwith`
  ([building](design/building-and-running.md#build-scripts)).
- **Output directory**: the directory in which a build script writes what it
  makes, given by `KNAPSAC_OUT_DIR`: a script entry in the central cache, or
  `script/<package>/` in `target/`
  ([building](design/building-and-running.md#what-a-build-script-makes)).
- **Include directories**: the directories that KnapSaC passes with
  `-Xp -I<dir>` to a module or executable and to its C files, so that the
  C compiler finds the headers of its package and of the modules that it uses
  ([building](design/building-and-running.md#c-files)).
- **Fingerprint**: the hash of everything that a module or executable in
  `target/` was built from. A module is built again when it changes
  ([building](design/building-and-running.md#fingerprints-what-changed-in-target)).
- **Settings file**: `settings.toml` in the user's configuration directory,
  with defaults such as `jobs` and `target`. `KNAPSAC_SETTINGS` gives another
  file ([building](design/building-and-running.md#the-settings-file)).
- **Unit**: what `knapsac debug` compiles: a module of any package of the
  build, written `<package>/<Module>`, or an executable of the project, written
  `exec/<name>`. A name without `/` is the project's module or executable of
  that name, and an error if the project has both
  ([building](design/building-and-running.md#knapsac-debug)).

## Commands

- **Global options**: KnapSaC's options that every command accepts, such as
  `--quiet`, `--verbose` and `--color`. They have two dashes, because options
  with one dash belong to `sac2c`
  ([command-line interface](design/command-line-interface.md#global-options)).
- **`knapsac init`**: the command that makes a directory into a new project
  ([the configuration file](design/configuration-file.md#knapsac-init)).
- **`knapsac build`, `knapsac run`**: the commands that build the project, and
  build and run one of its executables
  ([building](design/building-and-running.md#knapsac-build)).
- **`knapsac update`**: the command that chooses versions again and changes the
  lock file
  ([versions and the lock file](design/versions-and-lock-file.md#knapsac-update)).
- **`knapsac debug`**: the command that makes one call of `sac2c` with any of its
  options, to debug `sac2c`
  ([building](design/building-and-running.md#knapsac-debug)).
- **`knapsac clean`**: the command that removes everything in the project's
  `target/` except the project lock, `target/build.lock`
  ([command-line interface](design/command-line-interface.md#knapsac-clean)).
- **`knapsac cache list`, `knapsac cache clean`**: the commands that show the
  entries of the central cache with their last use, and remove them
  ([command-line interface](design/command-line-interface.md#knapsac-cache-clean)).

## Restricted file access

- **Test directory**: a temporary directory that KnapSaC may use. Without
  `real-directories`, every file that KnapSaC uses must be inside one
  ([restricted file access](design/file-access.md#the-test-directories)).
- **`real-directories`**: the Cargo feature that lets KnapSaC use any file. A
  build for real use needs it; tests and development builds never have it
  ([restricted file access](design/file-access.md#the-feature-real-directories)).
- **`KNAPSAC_TEST_DIR`**: the environment variable that gives the program its
  test directory
  ([restricted file access](design/file-access.md#the-test-directories)).
