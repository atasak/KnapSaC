# Phase 10: the new design

KnapSaC becomes a package manager for SaC only, which works like Cargo does for
Rust. It is no longer language-agnostic. This phase replaces the
[design pages](../../design/README.md) with the new design, and only changes
documents. Until it is wrapped up, the design pages still describe the previous
design, which was based on the thesis.

The previous plan, phases 3 to 9, is replaced by this phase and the phases after
it. Steps from that plan that are still useful keep their names, such as 3I6 in
[phase 11](phase-11.md). Its done design steps, 3D1, 3D9, 3D2 and 3D3, are in the
Git history. Their answers about the old code and the refactor branch still
hold: no code is copied from either.

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

Points for the design steps:

- **Decided by the user.** These decisions are the starting point for every other
  point:
    - **KnapSaC calls `sac2c`, and `sac2c` does not call KnapSaC**, as Cargo calls
      `rustc`. `knapsac build` gets and builds the dependencies, and passes their
      locations to `sac2c` with options such as `-T`, `-L`, `-o` and `-olib`. The
      first version needs no changes to `sac2c`. Changes such as linking by
      absolute path may follow later.
    - **Versions work as in Cargo.** Version requirements have Cargo's meaning:
      `"1.2"` means `^1.2`, and `=` gives an exact version. Versions are Git tags
      such as `v1.2.3`. A lock file stores the exact version and commit of every
      package. A build uses **one version of each package**, because SaC cannot
      use two modules with the same name. If no version fits all requirements, or
      two packages contain a module with the same name, the build fails with a
      clear error.
    - **One central cache holds the source code and the builds of dependencies**,
      so that they can be reused by every project. It can hold several versions of
      each package, and several builds of each version. Instead of a whole
      repository, KnapSaC may download only the snapshot of one version, if Git
      supports that. It must at least work with GitHub and GitLab, so it should
      use the Git protocol.
    - **The package index** is one file on the SaC website. It only lists
      packages and the locations of their Git repositories. Versions come from the
      Git tags. KnapSaC downloads the file and keeps a copy. The configuration
      file also allows dependencies with `git = "…"` and `path = "…"`. Modules
      that `sac2c` finds through `sac2crc`, such as the standard library, keep
      working without being declared.
    - **The files** are called `KnapSaC.toml`, written by people, and
      `KnapSaC.lock`, written by KnapSaC.
    - **All existing code is removed** ([phase 11](phase-11.md)). The test support
      crate may stay if it is still useful.
- **What can be kept from the previous design.** Decide for each part, and remove
  the rest. These parts seem useful:
    - the goals and problems in the [rationale](../../design/rationale.md): name
      clashes, versions, reproducibility and safety;
    - the [long-term direction](../../design/limitations-and-future-work.md#long-term-direction),
      which already describes the package index, the update command, the build
      and run commands, and the configuration file. Aliases are not possible
      (see below);
    - the separation of the [configuration file and the lock file](../../design/packages-and-versioning.md#manifest),
      and that dependencies never change without the developer's consent;
    - [dependencies of packages](../../design/dependency-resolution.md#dependencies-of-packages)
      and [several versions in one build](../../design/dependency-resolution.md#several-versions-in-one-build);
    - that a moved tag must be detected, for example by storing the commit
      ([gaps](../../design/dependency-resolution.md#gaps-and-contradictions));
    - [linking by absolute path](../../design/sac-compiler-integration.md#change-v-link-by-absolute-path),
      as a later change to `sac2c`, and the background on how SaC finds modules.

  These parts are dropped: the registry, stray and standalone modules,
  executables as registered items, `resolve` with its questions to the developer
  and stored candidates, `mark-as-module`, changes I to IV, the commands from the
  thesis, and backends for other languages. Decide which design pages are
  rewritten, merged or removed. The thesis stays as background. The rationale
  says briefly how the new design differs from it.
- **What `sac2c` does.** The previous step 3D10 read `sac2c` at commit
  `066561c7e3f3538baa6bb3579d442a8a55efead5` of 2026-11-09 on `develop`
  (`v2.1.0-PuurGeluk-327-g066561c7e`), in the user's clone at
  `/home/niek/sac/sac2c`. The AI may only read it with shell commands, and cannot
  run `sac2c` in the sandbox. Before using the clone, check that it is still at
  this commit. `target/claude/design/` holds the version in `sac2c-version.txt`
  and the full help in `sac2c-help.txt`. Paths are relative to `src/libsac2c/`.
  What 3D10 found:
    - **None of the changes I to IV for KnapSaC are in this version**, and no
      branch in the clone mentions KnapSaC.
    - **`sac2crc` is not a program**, but `sac2c`'s configuration.
      `ParseResourceFiles` in `global/resource.c` reads the file in the
      environment variable `SAC2CRC`, or else the global file, or else the one
      from the build. It then reads the user's `~/.sac2crc`, a file or a
      directory. `-C <name>` prints one setting and `-prsc` prints them all.
    - **Finding modules:** `modules/modulemanager.c`, lines 298 to 300, looks for
      `tree/<target_env>/<sbi>/lib<module>Tree<variant><extension>` in the search
      path for trees. `global/options.c` adds directories to the search paths,
      also for `-o`. `-T` adds a directory for trees, and `-L` one for libraries.
      `.` is in the default search path. Check in which order the directories are
      searched, so that KnapSaC's directories come first.
    - **Output:** the tree goes to `<o>/tree/<target_env>/<sbi>/`, and the code to
      `<olib>/<target_env>/<sbi>/`. Without `-olib`, the code goes to the
      directory of `-o`, and the default for both is the current directory.
      `-notree` makes no tree, and `-install` writes to the central repository.
      One directory can hold builds for several targets (`FMGRsetFileNames` in
      `global/filemgr.c`, `HandleModule` in `modules/cctools.c`).
    - **The linker searches by name.** `AddLibDependency` passes only
      `-l<module>Mod<variant>`, and `AddModLibPath` passes
      `<directory>/<target_env>/<sbi>` for each library directory. Nothing ties a
      library to the tree that was loaded, so both must come from the same
      package.
    - **Modules are known by name.** A module's tree stores only the names of
      its dependencies (`modules/dependencies.c`). Loaded modules, namespaces,
      library names and functions all use the module's name, and `use` and
      `import` have no syntax for aliases. Two modules with the same name
      therefore cannot be used in one build, and aliases would need large changes
      to `sac2c`.
    - **Type of file:** a file that starts with `module` or `class` is a module.
      Anything else counts as a program (`scanparse/parser.c`).
    - **`-M`** lists the dependencies of a file and exits, without looking up
      modules. KnapSaC could use it to check a package's modules.
    - **The compiler's own modules**, `preludename` and `rterrorname` in the
      configuration, are loaded for every program. Packages must not replace
      them.
- **The central cache.** Its location, and its layout for the source code and the
  builds of several versions. How KnapSaC lists the versions of a package, for
  example with `git ls-remote --tags`, and downloads one version, for example
  with a shallow fetch of one tag (`git fetch --depth 1`). Check that this works
  with GitHub and GitLab. Decide whether KnapSaC runs `git` or uses a library.
  What identifies a build, such as the commit, the builds of its dependencies, the
  version of `sac2c`, the target and the options. How processes that use the
  cache at the same time are kept apart, and how a failed download or build is
  cleaned up. How old entries are removed, and how a changed tag is detected.
- **The configuration file.** The fields of `KnapSaC.toml`: the package's name
  and version, its modules or how they are found, its executables, its
  dependencies from the index, from Git and from a path, and later build modes and
  options for `sac2c`. Whether a project has to be a package, and how a workspace
  with several packages works, if at all.
- **The lock file and version resolution.** The fields of `KnapSaC.lock`. The
  format of tags, and what happens to tags that are not versions. How versions
  are chosen, when the lock file changes, and what `knapsac update` does. How a
  conflict is reported, including two packages with a module with the same name.
  Pre-release versions, and dependencies on a commit or branch.
- **Building.** How a package is built in the cache and a project in its own
  directory, in which order, and with which options for `sac2c`. How programs
  find their libraries at run time. What `knapsac run` does.
- **The package index.** The format of the file and its location on the SaC
  website. When KnapSaC downloads it again, and how a package's identity is kept
  separate from the location of its repository.
- **The commands.** Which commands the first version has, such as `new`,
  `build`, `run`, `update` and commands to manage the cache, with their options,
  output and exit codes.
- **Restricted file access** (previously 3D11, agreed by the user). By default,
  KnapSaC can only use files in a temporary directory that is given explicitly.
  The Cargo feature `real-directories` turns this off, and cannot be combined
  with `test`, `doctest` or `debug_assertions`. Before each operation, the
  library checks the resolved paths and the repository root that Git finds, and
  that remotes are local and in the directory. Adapt this to the central cache,
  the network and `sac2c`, which uses files without these checks.
- **Structure and tests of the new code** (previously 3D8). How the code is
  divided into crates, which error types are used, and which library is used for
  property tests. Documentation examples that use `TestDir` show its import,
  because the crate is not published. Update the dependencies of the
  implementation steps in the next phases, and give them a *Done when*.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
