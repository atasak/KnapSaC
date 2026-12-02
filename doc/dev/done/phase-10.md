# Phase 10: the new design

KnapSaC becomes a package manager for SaC only, which works like Cargo does for
Rust. It is no longer language-agnostic. This phase replaces the
[design pages](../../design/README.md) with the new design, and only changes
documents. 10D1 sets the new structure of the pages and removes the previous
design, which was based on the thesis. Each later step fills in the outline for
its own topic. The SaC compiler page keeps its old contents until 10D2 rewrites
it.

The previous plan, phases 3 to 9, is replaced by this phase and the phases after
it. Steps from that plan that are still useful keep their names, such as 3I6 in
[phase 11](../plan/phase-11.md), and 3D11 and 3D8 here. Its done design steps, 3D1, 3D9,
3D2 and 3D3, are in the Git history. Their answers about the old code and the
refactor branch still hold: no code is copied from either.

**Decided by the user.** These decisions are the starting point for every step:

- **KnapSaC calls `sac2c`, and `sac2c` does not call KnapSaC**, as Cargo calls
  `rustc`. `knapsac build` gets and builds the dependencies, and passes their
  locations to `sac2c` with options such as `-T`, `-L` and `-o`. The
  first version needs no changes to `sac2c`. Changes such as linking by absolute
  path may follow later.
- **Versions work as in Cargo.** Version requirements have Cargo's meaning:
  `"1.2"` means `^1.2`, and `=` gives an exact version. Versions are Git tags
  such as `v1.2.3`. A lock file stores the exact version and commit of every
  package. A build uses **one version of each package**, because SaC cannot use
  two modules with the same name. If no version fits all requirements, or two
  packages contain a module with the same name, the build fails with a clear
  error.
- **One central cache holds the source code and the builds of dependencies**, so
  that they can be reused by every project. It can hold several versions of each
  package, and several builds of each version. Instead of a whole repository,
  KnapSaC may download only the snapshot of one version, if Git supports that. It
  must at least work with GitHub and GitLab, so it should use the Git protocol.
- **The package index** is one file on the SaC website. It only lists packages
  and the locations of their Git repositories. Versions come from the Git tags.
  KnapSaC downloads the file and keeps a copy. The configuration file also allows
  dependencies with `git = "…"` and `path = "…"`. Modules that `sac2c` finds
  through `sac2crc`, such as the standard library, keep working without being
  declared.
- **The files** are called `KnapSaC.toml`, written by people, and
  `KnapSaC.lock`, written by KnapSaC.
- **All existing code is removed** ([phase 11](../plan/phase-11.md)). The test support
  crate may stay if it is still useful.

Every design step adds its new terms to the [glossary](../../glossary.md),
removes terms that are no longer used, and revises the implementation steps that
it affects, including their *Done when*.

- [x] **Design steps** (*Steps and phases* in doc/dev/claude.md).

- [x] 10D1: **Design pages and terms** (stands alone). Decide for each part of the
  previous design whether it is kept, and remove the rest. Decide which design
  pages are rewritten, merged or removed, and set the new structure of the pages
  in `doc/SUMMARY.md`. New topic pages start as outlines, which the later steps
  fill in. Rewrite the overview and the [rationale](../../design/rationale.md):
  the goals and problems, and briefly how the new design differs from the thesis,
  which stays as background.
    - **These parts seem useful:**
        - the goals and problems in the rationale: name clashes, versions,
          reproducibility and safety;
        - the long-term direction,
          which already describes the package index, the update command, the
          build and run commands, and the configuration file. Aliases are not
          possible (see 10D2);
        - the separation of the configuration file and the lock file,
          and that dependencies never change without the developer's consent;
        - dependencies of packages
          and several versions in one build;
        - that a moved tag must be detected, for example by storing the commit
          (gaps);
        - [linking by absolute path](../../design/sac-compiler-integration.md#later-change-link-by-absolute-path),
          as a later change to `sac2c`, and the background on how SaC finds
          modules. 10D2 uses these.
    - **These parts are dropped:** the registry, stray and standalone modules,
      executables as registered items, `resolve` with its questions to the
      developer and stored candidates, `mark-as-module`, changes I to IV, the
      commands from the thesis, and backends for other languages.

  *Done when:* the overview, the rationale and the structure of the pages
  describe the new design, and no page that 10D1 keeps still describes the
  dropped parts. Pages that a later step rewrites may keep their old contents
  until then.
- [x] 10D2: **What `sac2c` does** (10D1). Describe on the SaC compiler page how
  KnapSaC uses `sac2c`, from 3D10's findings below. Move linking by absolute path
  there as a later change. The AI may only read the user's clone at
  `/home/niek/sac/sac2c` with shell commands, and cannot run `sac2c` in the
  sandbox. Before using the clone, check that it is still at commit
  `066561c7e3f3538baa6bb3579d442a8a55efead5` of 2026-11-09 on `develop`
  (`v2.1.0-PuurGeluk-327-g066561c7e`). `target/claude/design/` holds the version
  in `sac2c-version.txt` and the full help in `sac2c-help.txt`. Paths are
  relative to `src/libsac2c/`. What 3D10 found:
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
      `.` is in the default search path. **Still open:** check in which order the
      directories are searched, so that KnapSaC's directories come first.
    - **Output:** the tree goes to `<o>/tree/<target_env>/<sbi>/`, and the code
      to `<olib>/<target_env>/<sbi>/`. Without `-olib`, the code goes to the
      directory of `-o`, and the default for both is the current directory.
      `-notree` makes no tree, and `-install` writes to the central repository.
      One directory can hold builds for several targets (`FMGRsetFileNames` in
      `global/filemgr.c`, `HandleModule` in `modules/cctools.c`).
    - **The linker searches by name.** `AddLibDependency` passes only
      `-l<module>Mod<variant>`, and `AddModLibPath` passes
      `<directory>/<target_env>/<sbi>` for each library directory. Nothing ties a
      library to the tree that was loaded, so both must come from the same
      package.
    - **Modules are known by name.** A module's tree stores only the names of its
      dependencies (`modules/dependencies.c`). Loaded modules, namespaces,
      library names and functions all use the module's name, and `use` and
      `import` have no syntax for aliases. Two modules with the same name
      therefore cannot be used in one build, and aliases would need large
      changes to `sac2c`.
    - **Type of file:** a file that starts with `module` or `class` is a module.
      Anything else counts as a program (`scanparse/parser.c`).
    - **`-M`** lists the dependencies of a file and exits, without looking up
      modules. KnapSaC could use it to check a package's modules.
    - **The compiler's own modules**, `preludename` and `rterrorname` in the
      configuration, are loaded for every program. Packages must not replace
      them.

  *Done when:* the SaC compiler page describes how `sac2c` finds modules, where
  it writes its output, how it links, and its own modules, with the search order
  checked in the source code, and no longer describes changes I to IV.
- [x] 10D3: **The configuration file** (10D1). The fields of `KnapSaC.toml`: the
  package's name and version, its modules or how they are found, its
  executables, and its dependencies from the index, from Git and from a path.
  Whether build modes and options for `sac2c` are in the first version, or stay
  in [unplanned work](../unplanned-work.md#later-features). Whether a project has
  to be a package, and how a workspace with several packages works, if at all.
  Design `knapsac new`. Revise 12I1 and 12I3. *Done when:* the design describes
  each field with examples, and `knapsac new`, and 12I1 and 12I3 match it.
- [x] 10D4: **The central cache** (10D2). Its location, and its layout for the
  source code of several versions, with room for several builds of each version.
  10D6 decides what identifies a build. How KnapSaC lists the versions of a
  package, for example with `git ls-remote --tags`, and downloads one version,
  for example with a shallow fetch of one tag (`git fetch --depth 1`). Check that
  this works with GitHub and GitLab. Decide whether KnapSaC runs `git` or uses a
  library. How processes that use the cache at the same time are kept apart, and
  how a failed download or build is cleaned up. How old entries are removed, and
  how a changed tag is detected. Programs find their module libraries through
  the `rpath`, so a build must stay while a program uses it (10D2). Revise 13I1
  to 13I4. *Done when:* the design describes the cache and how it is filled, and
  phase 13 matches it.
- [x] 10D5: **The lock file and version resolution** (10D3, 10D4). The fields of
  `KnapSaC.lock`. The format of tags, and what happens to tags that are not
  versions. A repository can hold several packages (10D3), so a tag may need
  the package's name, such as `fft-v1.2.3`. How versions are chosen, when the
  lock file changes, and what `knapsac update` does. How a conflict is
  reported, including two packages with
  a module with the same name, or a package with a module that `sac2c` finds
  through `sac2crc`, including the compiler's own modules (10D2). Pre-release
  versions, and dependencies on a commit or branch. Revise 12I2 and phase 14.
  *Done when:* the design describes the lock file with
  examples, the choice of versions, conflicts and `knapsac update`, and 12I2 and
  phase 14 match it.
- [x] 10D6: **Building** (10D2, 10D4, 10D5). How a package is built in the cache
  and a project in `target/` in its own directory (10D3), in which order, with
  its libraries and executables, and with which options for
  `sac2c`. What identifies a build, such as the commit, the builds of its
  dependencies, the version of `sac2c`, the target and the options. How programs
  find their libraries at run time. In which directory `sac2c` runs, because `.`
  is in its search paths (10D2). Design `knapsac build` and `knapsac run`.
  How changes to the files of the project and its path dependencies are
  detected, so that they are built again: path dependencies are not in the
  cache, and the lock file records no times (10D5). In which order modules are
  built when packages depend on each other in a cycle, which is allowed if their
  modules are not ([versions](../../design/versions-and-lock-file.md#cycles)).
  Revise phase 15. *Done when:* the design describes building and running, with
  the exact calls of `sac2c` for an example project, and phase 15 matches it.
- [x] 10D9: **The options of `sac2c`** (10D2, 10D6). Expose `sac2c`'s options
  as options of `knapsac build` and `knapsac run`: options with one dash belong
  to `sac2c`, and KnapSaC's own have two dashes, so KnapSaC needs its own parser
  for that part. `-t` chooses the target. KnapSaC's build extracts the table of
  options from `sac2c`'s source code: `build.rs` runs the C preprocessor on
  `OPTanalyseCommandline` in `global/options.c` with its own `getoptions.h` and
  stand-ins for the other headers, so that the `.mac` files, such as
  `stdopt/optimize.mac` and `flags.mac`, fill in the families, and writes the
  result to Cargo's `target/`, not to the repository. Decide how options that
  depend on how `sac2c` was built are handled (`DBUG_OFF`, `ENABLE_DISTMEM`,
  `ENABLE_HWLOC`, `ENABLE_HASH`, `ENABLE_UUID`). The source code comes from a Git
  submodule of KnapSaC, pinned at a release of `sac2c`; a new `sac2c` with
  other options means a new version of KnapSaC. An option that the table does
  not know is an error. If the installed `sac2c` has another version than the
  table, KnapSaC prints a warning. Go over every option with the user and decide
  whether it is allowed, refused because KnapSaC passes it itself (such as
  `-o`, `-olib`, `-T`, `-L`, `-M`, `-install`, `-notree`), or refused because
  it stops or replaces the build (such as `-b`, `-C`, `-prsc`, `-V`, `-h`,
  `-noprelude`, `-nosaclibs`), and how relative paths of `-I` and `-E` are
  resolved, because `sac2c` runs in an empty directory. Decide what happens to
  an option that only applies to some targets, such as `-mt_bind`, when
  `knapsac build` builds several targets at once. Design named profiles
  in `KnapSaC.toml`, `[profile.<name>]` with `sac2c = [...]`, chosen with
  `--profile`, whose options come before those on the command line, and which
  are ignored in dependencies. Every option is an input of the build key and
  the fingerprint, in its order, and applies to every module of a build
  ([building](../../design/building-and-running.md#options-for-sac2c)). Revise
  phase 15. *Done when:* the design describes the table and how it is made,
  each option's class, the profiles and the command line, and phase 15
  matches it.
- [x] 10D7: **The package index** (10D3, 10D4, 10D5). The format of the file and its
  location on the SaC website. Each entry gives only a package's name and its
  Git repository; the root `KnapSaC.toml` says where the package is (10D5).
  What the lock file does when the index gives another URL for a locked
  package (10D5). When KnapSaC
  downloads it again, and how a package's identity is kept separate from the
  location of its repository. Revise
  phase 16. *Done when:* the design describes the index with an example, and
  phase 16 matches it.
- [x] 10D8: **The commands** (10D3, 10D4, 10D5, 10D6, 10D7, 10D9). The steps before
  design their own commands. This step designs the commands that manage the
  cache, and the rules for all commands: the list of commands in the first
  version, global options, output, errors and exit codes. Check that no command
  is missing. Revise 13I5 and 17I1. *Done when:* the command-line page describes
  every command of the first version with its options, output and exit codes, and
  13I5 and 17I1 match it.
- [x] 3D11: **Restricted file access** (10D4, 10D6). The user agreed to this. By
  default, KnapSaC can only use files in a temporary directory that is given
  explicitly. The Cargo feature `real-directories` turns this off, and cannot be
  combined with `test`, `doctest` or `debug_assertions`. Before each operation,
  the library checks the resolved paths and the repository root that Git finds,
  and that remotes are local and in the directory. Adapt this to the central
  cache, the network and `sac2c`, which uses files without these checks. The
  earlier version of this step is in the Git history, in phase 3 before commit
  `776218a`. *Done when:* the design describes this, 3I7 matches it, and every
  step that changes how files are written depends on 3I7.
- [x] 3D8: **Structure and tests of the new code** (10D1, 10D2, 10D3, 10D4, 10D5,
  10D6, 10D7, 10D8, 10D9, 3D11). How the
  code is divided into crates (the user decided to merge the three crates into
  one; [restricted file access](../../design/file-access.md) relies on a global
  set of test directories that `TestDir` fills, so decide how `TestDir` reaches
  it and whether documentation tests can use it), which error types are used, whether the test
  support crate stays, and which library is used for property tests. Add a rule
  to the [conventions](../conventions.md): documentation examples that use
  `TestDir` show its import, because the crate is not published. Update the
  dependencies of the implementation steps in phases 11 to 17, and give each of
  them a *Done when*. *Done when:* the conventions describe this, and every
  implementation step in phases 11 to 17 has its design steps as dependencies and
  a *Done when*.
- [x] 10D10: **Checks on input** (10D3, 10D4, 10D5, 10D6, 3D11). From the
  design check (R1, R16). URLs come from every dependency's `KnapSaC.toml`,
  from the index and from `KnapSaC.lock`, which changes in pull requests, and
  the lock file's `commit` and `dir` become cache paths. Decided by the user:
    - Every call of `git` passes `--end-of-options` before a URL. URLs that
      start with `-` are refused, and only `https`, `ssh`, `git`, `file`, paths
      and scp-like URLs (`user@host:path`) are allowed. Say how a scp-like URL
      is normalized for the repo key.
    - When the lock file is read, names follow the name rules, `commit` and
      `rev` are 40 or 64 hexadecimal digits, and `dir` is relative without
      `..`. Target names and module names are checked before they are used in
      paths.
    - Symbolic links are not followed when modules are found and fingerprints
      are computed, and only regular files are used.

  Revise 12I1, 12I2, 13I2, 13I4, 15I4 and 15I2. *Done when:* the design
  describes these checks, and those steps test them.
- [x] 10D18: **One library per package** (10D3, 10D9). From the user's review.
  `[[library]]` is taken out of `KnapSaC.toml`: a package has one optional
  library directory, and zero or more executables. Decide how the directory is
  given or found, whether the library still has a name of its own, what
  `knapsac init --lib` writes, and what replaces the rule that a package has at
  least one library or executable. Update the examples and the profiles of
  libraries on every design page, and the glossary. Revise 12I1, 12I3 and 15I5.
  *Done when:* the design describes one optional library directory, no page
  shows `[[library]]`, and those steps match it.
- [x] 10D19: **Flat module names** (10D6, 10D10, 10D18). From the user's review.
  In SaC, a module name is one identifier, not a chain of identifiers. The files
  in the library's nested directories are listed recursively into one flat list
  of modules, each named after its file. Check that every design page agrees,
  such as the module graph, fingerprints, build entries and clashes, and decide
  what happens when two files in different subdirectories have the same name.
  Revise 12I1 and 15I5. *Done when:* the design describes this, and those steps
  test it.
- [x] 10D11: **Interrupted and failed work in the cache** (10D4, 10D6, 10D7).
  From the design check (R2, R8, R18, R19). Decided by the user:
    - Whether a file exists in a manifest entry is decided from the commit's
      tree, which is local after the fetch without contents
      (`git ls-tree <commit> -- <path>`). Any failure to read a file that
      exists is an error, and no entry is made, so that a network failure is
      never cached as a missing `KnapSaC.toml`.
    - Before an entry is made, `tmp/<entry>`, `tmp/<entry>.git` and
      `tmp/<entry>.cwd` are removed, and `target/<t>/<p>/work/<n>/` is emptied
      before it is used.
    - `knapsac cache clean` removes the files in `locks/`, because it holds
      `cache.lock` exclusively.
    - The index's copy is written before its `ETag`. A download that cannot be
      read falls back to the copy with a warning.

  Revise 13I1, 13I3, 13I5, 13I6, 15I1, 15I2 and 16I1. *Done when:* the design
  describes this, and those steps test it.
- [x] 10D12: **The project lock** (10D5, 10D6, 10D8). From the design check
  (R3, R17). Decided by the user: `knapsac build`, `run`, `debug` and `update`
  take `target/build.lock` before they read the lock file, so that two commands
  in one project never both write it. `knapsac run` releases `build.lock` and
  `cache.lock` before it starts the program, as Cargo does. The program runs in
  the current directory; correct the [file access](../../design/file-access.md)
  page, which says the project's directory. Revise 14I3, 15I2, 15I3 and 15I8.
  *Done when:* the design describes which command holds which lock and when,
  and those steps test it.
- [x] 10D13: **Tags and sources** (10D5). From the design check (R5, R20).
  Decided by the user:
    - A `v<version>` tag is skipped without a warning when the root package at
      that commit has another name. The warning remains for a file that cannot
      be read, and for a `<name>-v<version>` tag whose package is missing.
    - Two tags for one version on different commits are only checked for the
      version that is tried. When both forms point to one commit, the lock file
      records the `<name>-v<version>` tag.
    - Two path dependencies that declare a Git package with different `branch`
      values disagree, with the error for another source.
    - `--locked` without a lock file is an error, as in Cargo.
    - When `--locked` fails because the index gives a new URL, the error
      suggests `knapsac update <name>`.

  Revise 14I1, 14I3 and 16I2. *Done when:* the design describes this with
  examples, and those steps test it.
- [x] 10D14: **The index in tests** (10D7, 3D11). From the design check (R4).
  Without `real-directories` the download code refuses to run, but 16I1 tests
  the download, and the built-in fake index cannot name remotes in a test
  directory. Decided by the user: the HTTP download is behind a trait, and tests
  use a fake, so that the conditional request, the `ETag` and the fallback are
  tested without the network. The fake index `dev/assets/index.toml` is
  dropped: in a build without `real-directories`, a missing `KNAPSAC_INDEX` is
  an error. Revise 16I1 and 3I7. *Done when:* the design describes this, and
  16I1's *Done when* can be met without the network.
- [x] 10D15: **Calling `sac2c`** (10D2, 10D6, 10D8, 10D9). From the design check
  (R6, R7, R10, R14, R15, R20). Decided by the user:
    - **Finding `sac2c`:** the global option `--sac2c <path>`, else the
      environment variable `KNAPSAC_SAC2C`, else `PATH`. If none gives a
      `sac2c`, KnapSaC fails with a clear error.
    - **Output only:** a new class of options, such as `-v`, `-cti-*`,
      `-colors` and `-print*`. They are left out of build keys and
      fingerprints, and passed only for modules in `target/`.
    - **`-t`, `-target`, `-h` and `-help`** are found through the table's order
      first, and only then handled by KnapSaC, so that `-trace a` is not read
      as target `race`.
    - **`-install`** is always refused, also with `real-directories`.
    - **A failed `-M`** of a module in a scan entry only gives an error when
      that module is used.
    - **The check for modules that `sac2c` finds** also asks `sac2c -C` for
      `VARIANT` and `TREE_DLLEXT`, and lists trees with and without the
      variant.
    - **`knapsac debug <unit>`** gives an error when an executable and a module
      of the project have the same name, and asks for `<package>/<Module>`,
      which always means the module.

  Revise 12I4, 14I4, 15I4, 15I5, 15I7 and 15I8, and add `-trace` and `-tog` to
  15I7's *Done when*. *Done when:* the design describes this, and those steps
  test it.
- [x] 10D16: **`knapsac init` without wipe** (10D3). From the design check (R9).
  Decided by the user: `--existing wipe` is dropped. In a directory that is not
  empty, `init` asks whether to add the project to it, and the flag
  `--existing-project` skips the question. Without a terminal and without the
  flag, `init` fails. After a failure, it removes only what did not exist
  before, also when `git init` reinitialized an existing `.git`. `/target/` is
  added to an existing `.gitignore`, also when KnapSaC did not run `git init`.
  Revise 12I3. *Done when:* the design describes this, and 12I3 tests it.
- [x] 10D17: **Wording** (10D1 to 10D16). From the design check (R22). Remove
  "the design is being written" from the overview and the glossary, and the
  reference to *Gaps and contradictions* sections, which no page has. Remove
  `-olib`, which no call uses, from the overview's diagram and the decisions at
  the top of this phase. Make clear that `sac2c -M` runs in an empty directory,
  not in the source entry. Give different repositories different repo keys and
  commits in the examples. Add "unit" and the use files (`.built`, `.compiled`,
  `.ran`) to the glossary, and say that `knapsac clean` keeps `build.lock`.
  *Done when:* these are fixed.
- [x] 10D20: **Failures and use in the cache** (10D4, 10D6, 10D11, 10D13). From
  the repeated design check (R2, R3, R6, R7). Decided by the user:
    - **A failed `sac2c -M`** is stored in the scan entry only when `sac2c`
      exits normally with an error code. When a signal stops it, that is an
      error at once, and no scan entry is made.
    - **The use file of a source entry** is set whenever a command needs the
      entry, also for the check of module clashes, as `.compiled` is for build
      entries. Choose whether it is renamed, such as to `.used`.
    - **A symbolic link on the way to a `KnapSaC.toml`** in a release skips the
      version with a warning, like a broken release. Show the `git ls-tree`
      call for each part of the path, so that a link in a directory on the way
      is found.
    - **Wording:** a `KnapSaC.toml` that "is not valid" skips a version; "cannot
      be read" is kept for failures of the disk or the network, which are
      errors.

  Revise 13I4, 13I5, 13I6, 15I1 and 15I5, and test a link in a directory on
  the way and a `sac2c -M` stopped by a signal. *Done when:* the design
  describes this, and those steps test it.
- [x] 10D21: **More checks on input** (10D5, 10D10, 10D15, 3D11). From the
  repeated design check (R1, R8, R9, R10, R12, R16). Decided by the user:
    - **Restricted file access** allows KnapSaC, read-only, to look up `sac2c`
      in `PATH` and to list the directories that `sac2c -C` and
      `SAC_TREE_PATH` give.
    - **The lock file's `dir`** is found again from the manifest entry, and a
      difference makes the lock file one that does not fit. `source`, and which
      fields an entry of each kind may have, are checked when it is read.
    - **Module names are compared without case** in the check of clashes
      between packages and against the modules that `sac2c` finds.
    - **`branch` in `KnapSaC.toml`** follows the rules of
      `git check-ref-format`, as in the lock file, and **`rev`** is turned into
      lowercase when it is read.
    - **The lock file's temporary file** is `.KnapSaC.lock.tmp` next to it. A
      leftover is removed before writing, and fingerprints leave it out.
    - **Git 2.24 or newer** is needed, for `--end-of-options`. KnapSaC checks
      `git --version` once, with a clear error.

  Revise 3I7, 12I1, 12I2, 13I2, 14I2, 14I3, 14I4 and 15I4. *Done when:* the
  design describes this, and those steps test it.
- [x] 10D22: **Wording, second round** (10D1 to 10D19). From the repeated design
  check (R4, R5, R13, R14, R15, R17, R18). Add `VARIANT` and `TREE_DLLEXT` to
  the `sac2c -C` call in the building example. Remove the sentence about *Gaps
  and contradictions* from the overview. Add `knapsac cache list` (shared
  `cache.lock`) and `knapsac init` (no lock) to the table of locks. Add the
  format and the trees to "build identity" in the glossary, and the error for
  an executable and a module with one name to "unit". In `knapsac clean`, give
  the reason for keeping `build.lock` directly: removing it while another
  command waits for it would let two commands build at once. Say on the page
  about `sac2c`'s options that in `knapsac run -h bench`, `bench` is a help
  page. Rename the `fft` in `numerics` in the examples, such as to `fft2d`.
  *Done when:* these are fixed.

- [x] **Design check** (*Procedures* in doc/dev/claude.md).
  The check found R1 to R22, which the user decided. 10D10 to 10D17 come from
  it, and 10D18 and 10D19 from the user's review. R21: the first version keeps
  `knapsac debug`, several profiles and targets in one command, and the last
  use from module libraries. The repeated check found R1 to R18, which the user
  decided: 10D20 to 10D22 come from it, and R11 (10D18's entry speaks of one
  library directory, the design allows several) needs no change. The user
  decided not to repeat the check for 10D20 to 10D22.

- [x] **All checks** (*Procedures* in doc/dev/claude.md).

- [x] **Wrap-up** (*Procedures* in doc/dev/claude.md).
