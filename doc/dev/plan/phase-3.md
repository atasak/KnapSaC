# Phase 3: foundation

This phase replaces the old code and builds the data model and reliable storage
for the registry. It covers modules, executables, stray and standalone
dependencies, and choices with their candidates. Packages come in
[phase 5](phase-5.md).

**We start over** ([why](../roadmap.md)). KnapSaC is not in use, and is not
released until it is ready. Anything may be removed before the first release. The
new code must avoid the [known problems](../problems.md) of the old code and the
refactor branch. Steps name the problems that matter most to them.

**Dropped steps:** 2I2 and 2I4 would have fixed the old commands, which are now
removed. In phase 4, 4I5 and 4I6 are not needed either. Their numbers are not
used again.

- [x] **Design steps** (*Steps and phases* in doc/dev/claude.md).

Each design step also revises the implementation steps that it affects, in this
phase and later ones.

- [x] 3D1: **Newer code** (stands alone). Is there any newer code, for KnapSaC or
  `sac2c`, that should be used? The thesis describes
  [features that are not here](../README.md#the-thesis-compared-with-the-code).
  Phase 6 also needs the answer. **Answer:** the user asked, and there is no
  newer code. Nothing has to be compared before 3D2.

- [x] 3D9: **The overall design** (3D1). Go over the whole design with the user
  before any details, so that both have the same understanding. Discuss these
  topics one at a time:
    - **The ideas behind KnapSaC.** Which problem does it solve, and for whom?
      What should it do, and what not? Start with the
      [design rationale](../../design/rationale.md) and the
      [concepts](../../design/concepts-and-terminology.md). Does the design still
      describe what the user wants?
    - **The ideas behind the implementation.** What are the main parts, such as
      the registry, the packages and the compiler interface? How do they work
      together, and why? How do the current code and the refactor branch differ
      from this?
    - **The path from the current code to that design.** Do the phases, their
      order and the open steps still fit? File paths are part of 3D5.

  Then give each point for the design of phase 3 in unplanned work a place in the
  plan, or reject it. Only decide where it belongs, not its details. *Done when:*
  the user agrees with the description of all three topics in the design and
  development pages, the plan matches it, and no points are left.
- [x] 3D2: **The refactor branch** (3D1, 3D9). How should `module_deps_refactor_2`
  be used? If it is ported, which parts? **Answer:** it is not merged or ported.
  We [start over](../roadmap.md). The branches stay as a reference until the
  rewrite is finished, but no code is copied from them directly. *Done when:* the
  user approves the chosen option in [The refactor branch](../roadmap.md), and
  the implementation steps match it.
- [x] 3D3: **Existing data and commands** (3D2). Must existing registries and
  manifests be converted? Must the current commands keep working? **Answer:** no.
  3I6 removes all current commands, including `initialize`, and their data model.
  An unknown registry format gives a clear error, and KnapSaC never overwrites
  that file (3I2). *Done when:* the user approves these answers, and each has a
  matching implementation step.
- [ ] 3D10: **Check `sac2c`** (3D1, 3D9). This step only involves reading. The
  user has the source code. Choose a version together, and record it. The AI
  needs read access to the source code, and the user decides how to give it. Ask
  the user to run `sac2c -h` and `sac2crc -h`, and the command that shows the
  version. Find out:
    - which of [changes I to IV](../../design/sac-compiler-integration.md#overview)
      it already has, and how its calls compare with KnapSaC's design;
    - what `sac2crc` returns, and whether `sac2c` can check its fallback in every
      build, as `resolve` needs;
    - which program can ask the developer, and how it knows that it cannot ask;
    - when `sac2c` knows whether a file is a module, and so whether
      `mark-as-module` is needed;
    - whether [aliases](../../design/limitations-and-future-work.md#long-term-direction)
      seem possible.

  Package builds are part of [phase 5](phase-5.md), and the details of linking
  are part of [phase 6](phase-6.md). *Done when:*
  [SaC compiler integration](../../design/sac-compiler-integration.md) describes
  the checked version and the answers, and 3D4, 3D7 and the points of phases 4
  and 6 match them.

  **Not finished.** The relevant code has been read. Only this note and the
  sentence about `knapsac build` in unplanned work were added.
  The paths below are relative to `src/libsac2c/` in the clone.
    - **Open decisions 4 and 5.** The user will answer these in the next session.
      Explain them again, with the example below. These are the AI's
      recommendations, which the user has not agreed to yet:
        - **4:** design indirect dependencies, described below, in 3D7 and phase
          4. As a starting point, use `X`'s recorded choice for `Y`, and stop with
          a clear error if one build needs two different modules called `Y`. Also
          cover stray modules, whose dependencies are not recorded. In phase 6,
          `sac2c` passes on which module needs `Y`.
        - **5:** do not use KnapSaC in a build with source code from standard
          input, because it has no path. Also never use it to find the compiler's
          own modules (`preludename` and `rterrorname`), even for another module.
          Otherwise, a registered module with the same name could be chosen.
    - **Agreed decisions 1 to 3.** They are not in the design pages or the other
      steps yet:
        - **1:** replace `mark-as-module` by one registration that includes the
          type and, for a module, its name. A class counts as a module. If parsing
          fails later, the entry stays.
        - **2:** store output locations under names that the compiler chooses,
          such as `tree` and `code`. The core does not interpret these names. 3D4
          decides the format, and what happens if a location is missing, for
          example with `-notree`. `sac2c` adds the directories for the target.
        - **3:** `knapsac resolve` asks the developer itself, through `/dev/tty`,
          and only writes its result to standard output. It does not ask if it
          cannot open `/dev/tty`, or if an option says so. Automated builds
          should use that option. Phase 4 decides its name, and what happens if
          parallel builds ask at the same time. The user adds that a later
          `knapsac build` can ask in the terminal in which it was started. This
          is also in [unplanned work](../unplanned-work.md#later-features).
    - **Access:** the user gives read-only access to their clone, with
      `sandbox.filesystem.allowRead` in `.claude/settings.local.json`. The Read
      tool is refused there, but the user allows read-only shell commands. We check
      the commit that is checked out there. The user does not know whether
      changes I to IV from 2023 were merged. Check this in the code and the Git
      history, including other branches.
    - **Version:** the clone is `/home/niek/sac/sac2c`, on `develop`, at
      `066561c7e3f3538baa6bb3579d442a8a55efead5` of 2026-11-09
      (`v2.1.0-PuurGeluk-327-g066561c7e`), without uncommitted changes. The
      installed debug build, `2.1.0-PuurGeluk-327-g06656`, matches this commit.
      It was built on 2026-11-30 at 11:46:46, when the files in `build_d` were
      also made. Its help names that clone's `build_d` as its build directory, so
      it was very probably built there.
    - **Changes I to IV are not in this version.** The code for parsing, finding
      and loading modules, and linking does not call another program to find
      modules. 6I2 must therefore implement all four. The text files at this commit do
      not mention KnapSaC, and neither do the commit messages on any branch in
      the clone. In the history of `src`, `cmake`, `setup` and `CMakeLists.txt`,
      apart from the changes made in merge commits, the only matches are two
      comments about "knapsack" that have nothing to do with KnapSaC. The clone
      has its full history, but no `FETCH_HEAD`, so it was probably not fetched
      after it was made. On other branches, the changes could still exist under
      another name.
    - **`sac2crc` is not a program**, but `sac2c`'s configuration.
      `build_d/sac2crc_d` is a file. `ParseResourceFiles` in `global/resource.c`
      reads the file in the environment variable `SAC2CRC`, or else the global
      file, or else the one from the build with its `.local` file. A build with
      uncommitted changes skips the global file. It then reads the user's
      `~/.sac2crc`, which is a file or a directory. Remove `sac2crc -h` from this
      step.
    - **Finding modules:** `modules/modulemanager.c`, lines 298 to 300, looks for
      `tree/<target_env>/<sbi>/lib<module>Tree<variant><extension>` with
      `FMGRfindFile (PK_tree_path, …)`. The thesis only has `tree/host/`, without
      the last directory or the variant. `global/options.c` adds directories to
      the search paths, also for `-o`. `modules/cctools.c`, line 627, uses
      `PK_lib_path` for the linker.
    - **The fallback can be checked in every build.** `MODMfindModule` is used
      before a module is loaded, both in `cache_module` in the parser and in
      `AddModuleToPool`. It returns the path of the first tree that it finds, or
      nothing. The path can be relative, because `.` is in the default search
      path, so it must be made absolute. If a variant is missing, it shows a
      warning and tries the base version. If that is missing too, it reports an
      error. For `resolve`, the search must not report this error, because
      KnapSaC may know the module.
    - **The linker searches separately.** `AddLibDependency` only passes
      `-l<module>Mod<variant>`. `AddModLibPath` passes
      `<directory>/<target_env>/<sbi>` for each directory in `PK_lib_path`.
      Nothing connects this library to the tree that was loaded, so the tree and
      the code can come from different modules. The fallback must find both.
    - **Indirect dependencies:** a module's tree only stores the *names* of its
      dependencies (`modules/dependencies.c`). `BuildDependencyClosure` loads
      them by name for a program, and `serialize/deserialize.c` also loads
      modules by name. Neither knows which source file needs the module. Suppose
      `P` uses `X`, and `X` was built with one of two modules called `Y`. When
      `P` is built, `resolve` for `P` does not use `X`'s choice, so it could
      choose the other `Y`. Loaded modules are also kept by name, so if `P` uses
      a different `Y` itself, the first one that was loaded is used for both.
    - **A module can have two output directories,** according to the help (lines
      90 to 99). `-o` is for its tree and `-olib` for its code. Without `-olib`,
      the code also goes to the directory of `-o`. `-install` writes to the
      central repository instead. `-T` adds a search path for trees, and `-L` one
      for modules. KnapSaC
      [stores one location](../../design/compiler-integration.md#requirements-for-the-toolchain),
      so this affects 3D4 and phases 4 and 6. `FMGRsetFileNames` in
      `global/filemgr.c` and `HandleModule` in `modules/cctools.c` confirm it.
      The code goes to
      `<olib>/<target_env>/<sbi>/`, and the tree to
      `<o>/tree/<target_env>/<sbi>/`. The default for both is the current
      directory, and `-notree` makes no tree. The general help's `<name>.a` and
      `<name>.so` leave out these directories. One directory can contain builds
      for several targets.
    - **Other options in the help:** `-M` lists the dependencies of a file and
      exits, `-C <name>` prints one setting and `-prsc` prints them all. The
      environment variable `SAC2CRC` selects a configuration file. The help does
      not mention KnapSaC. `parse_for_dependencies`, which lists the
      dependencies, only reads tokens. It does not look up modules, so it does
      not need `resolve`.
    - **Type of file:** `scanparse/parser.c` sets it on lines 6904 and 6905
      (module), 7002 and 7003 (class), and 7022 and 7023 (program). The type is
      already known earlier. `parse` calls `OPTcheckOptionConsistencyForTarget`
      when it knows the type, and a module's or class's name, but before it
      parses the definitions, where `use` and `import` look up modules. A file
      that does not start with `module` or `class` counts as a program, even if
      parsing fails later. The output directories are only stored after parsing,
      but depend only on the options, configuration and current directory. Source
      code can also come from standard input (`scanparse/scnprs.c`), and then has
      no path.
    - **Asking the developer:** a search for common input functions found no clear
      prompt for the developer, but did not check every match. `global/globals.c`
      uses `isatty` for standard error (line 695) and standard output (line 723),
      but only for line lengths and colours. `sac2c` can read the source code
      from standard input, so a prompt should not use that.
    - **Aliases:** `use` and `import` have no syntax for them
      (`handle_interface` in the parser). Loaded modules, namespaces, library
      names and functions in the tree all use the module's name. Two modules with
      the same name therefore cannot be used together just by adding syntax. This
      would need large changes to `sac2c`.
    - **Left:** decisions 4 and 5. Then change the design pages, 3D4, 3D7 and
      phases 4 and 6, and correct this step's text about `sac2crc -h`. Update
      aliases in unplanned work and the long-term direction. Then ask the user to
      approve the changes. Before using the clone again, check that it is still at
      the commit under *Version*. `target/claude/design/` contains the version in
      `sac2c-version.txt` and the full help in `sac2c-help.txt`. The help has only been searched for
      the topics of this step. The path of `sac2c` is no longer needed. The AI
      cannot run `sac2c` in the sandbox.
- [ ] 3D4: **Registry contents** (3D2, 3D3, 3D10). Design the format for modules,
  executables, stray and standalone dependencies, and choices. How is the format
  version stored, and how are older, newer and unknown formats handled? What must
  be stored with a choice to
  [recognize new candidates](../../design/dependency-resolution.md#resolving-a-module-name),
  including modules that only the fallback finds? Which key should Figure 50 use?
  The format may differ from the thesis where that is clearly better. For example,
  named fields could replace the array in `Stray`, which stores the identifier
  twice. A missing identifier should not be what marks an executable. Describe
  each difference. See the
  [gaps](../../design/registry-format.md#gaps-and-contradictions). Packages are
  part of *The registry for packages* in [phase 5](phase-5.md), which may change
  the format version. *Done when:* the registry format describes this, and its
  gaps on these topics are removed.
- [ ] 3D5: **Paths** (3D4). How are relative paths, `..`, symbolic links, and
  missing or moved files handled? What about paths that JSON cannot represent?
  Include the path of the registry itself. *Done when:* the registry format
  describes this, and its gap about paths is removed.
- [ ] 3D6: **Reliable storage** (3D3, 3D4, 3D5). Decide the registry's file name
  and location, how it is locked and written, and how corrupt files are handled.
  Loading and saving must use the same rule for the file extension, if there is
  one. A lock must cover reading, changing and writing the file. Processes that
  reach the same registry by different paths, such as through a symbolic link,
  must use the same lock. Library code always gets the path from its caller.
  *Done when:* the registry format describes this, and its gap about file
  handling is removed.
- [ ] 3D7: **Registry rules** (3D4, 3D5, 3D10). What happens to dependencies when
  a module is removed or renamed? A renamed module's new identifier may already
  be a key in the same `dependencies` object, and the source code may still use
  the old one. How do modules with the same identifier but different source paths
  work? Turn the design's rules for
  [new candidates](../../design/dependency-resolution.md#resolving-a-module-name)
  into rules for the registry. When are two modules that only the fallback finds
  the same? Which steps implement all rules for new candidates? When is each rule
  checked? The output, prompts and exit codes are part of the points in
  [phase 4](phase-4.md). *Done when:* the
  [rules](../../design/registry-format.md#rules-for-a-consistent-registry) give
  the answers, and 3I3 and 4I1 match them.
- [ ] 3D11: **Restricted file access** (3D5, 3D6). By default, KnapSaC can only
  use files in a temporary directory. The user has agreed to this step. Work out
  this proposal:
    - Without the Cargo feature `real-directories`, KnapSaC only uses paths in one
      new temporary directory, which is given explicitly. The feature is off by
      default, also in release builds. KnapSaC refuses other paths and never
      redirects them. If no directory is given, it stops.
    - Compilation fails if the feature is combined with `test`, `doctest` or
      `debug_assertions`. This does not cover integration tests in release mode,
      so test commands never enable the feature.
    - The caller gives the directory to the library, without global state. Before
      each operation, the library checks the resolved paths, including `..`,
      symbolic links and the parents of new files. It also checks the repository
      root that Git finds, and that remotes are local and in the directory.
    - Decide how this works for compilers that KnapSaC starts, and for
      [backends](../../design/compiler-integration.md#backends). Both can use
      files without the library's checks.

  Coordinate this with 3D8. *Done when:* the design describes this, 3I7 matches
  it and has a *Done when*, and every step that changes how files are written
  depends on 3I7.
- [ ] 3D8: **Structure and tests of the new code** (3D2, 3D3, 3D4, 3D5, 3D6, 3D7,
  3D11). How is the code divided into the core crate, the command package and the
  [backends](../../design/compiler-integration.md#backends), and what are the
  crates called? Where does the backends' trait go? How are backends found and
  chosen? For loading them as dynamic libraries in [phase 9](phase-9.md), compare
  our own C interface with crates such as `abi_stable` and `stabby`, and choose
  one, so that the trait fits it. Do not decide which calls backends handle
  without a good reason. Which error types and identifier types are used?
    - Choose the library for property tests, as the
      [conventions](../conventions.md#tests) require.
    - Add a rule to the conventions: documentation examples that use `TestDir`
      show its import, because the crate is not published. Examples with paths
      check the path, such as the package's root (R12).
    - Update the dependencies of the implementation steps.

  *Done when:* the development pages describe these decisions, and each open
  implementation step in this phase has the right dependencies and a *Done when*.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 3I6: **Replace the old code** (3D2, 3D3, 3D8; after 2I1; R7). Remove the old
  library and program with their tests, and all dependencies that are no longer
  used. Set up the new core crate and command package. At first, the program only
  has its basic help. Use the newest suitable `clap`, at least 4.6.10, and check
  which version of Rust it needs. Keep the test support crate. It was not written
  for the old code, and does not use it.
    - Update the development pages and the procedures. Keep the problems that
      later steps name in [Known problems](../problems.md), but say that the old
      code has been removed.
    - The reason for the permanent rule about a temporary registry, under
      [Tests](../claude.md#tests), mentions `initialize` and problem 1. Update the
      reason, but keep the rule.

  *Done when:* no old command or data model is left, the workspace builds, its
  tests pass, and the program shows its help. Formatting, Clippy and API
  documentation may still have failures that existed before this step. 3I4 fixes
  these.
- [ ] 3I4: **Known failures in the checks** (after 3I6). 3I6 removes the code with
  the Clippy and API documentation failures. Fix the formatting that is left, and
  anything else that still fails. Remove
  [Known failures](../procedures/all-checks.md#known-failures) from the
  procedure, and the references to it. *Done when:* formatting, Clippy and API
  documentation pass, and all tests pass.
- [ ] 3I5: **Update `git2`** (after 2I1, 3I4; R6, and R7, R9 and R12 from phase 2).
  Update it from 0.14.4 to 0.21.0, or a newer version if there is one, in
  `src/test_support`. Read the release notes first. In 0.21.0, many functions that
  return text now return a `Result`. Do not hide these errors. Also read the
  advisories for CVE-2024-24575 and CVE-2024-24577, and record whether they affect
  KnapSaC. According to its changelog, `git2` 0.18.2 fixed them by updating
  `libgit2`. Since 0.21.0, HTTPS and SSH are off by default. The test support
  crate does not need them. [Phase 8](phase-8.md) decides this for downloads. Test
  cloning and finding repositories with temporary local repositories. In
  `src/test_support`:
    - **Before the first clone test,** check in the new libgit2 how it finds
      repositories, and which settings change where a clone reads or writes.
      `changes_clone` was checked against libgit2 1.4.5. Update it if needed.
      Check whether the exception in the [conventions](../conventions.md#tests)
      is still needed, and reconsider the limit described in 2I5.
    - Nothing tests that `assert_safe_to_clone` refuses unsafe settings. Make it
      `pub(crate)`, and test it with a configuration file in a `TestDir`, opened
      with `Config::open`. Include a safe setting, one without a value, a
      mixed-case `insteadOf`, and `core.worktree`. Check for the exact setting in
      each error. Replace the test of the private `changes_clone`. Also test a
      wrong root in `assert_repository_root`.
    - `assert_no_repository` uses `Repository::discover`, which finds **and
      opens** a repository. From reading, it could miss a parent repository that
      cannot be opened, for example if its `core.worktree` is missing. Use a
      function that only finds the path, if there is one. Otherwise, describe the
      limit in its comment.

  *Done when:* the tests pass, including the new ones, the result for both
  advisories is in [Known problems](../problems.md), and the conventions and
  comments describe the results of the checks of libgit2.
- [ ] 3I8: **Library for property tests** (3D8; after 3I6). Add the library that
  3D8 chooses, only as a development dependency. *Done when:* a small property
  test passes, and fails if the rule that it tests is broken on purpose.
- [ ] 3I1: **Data model** (3D4, 3D5, 3D8; after 3I4, 3I8). Write the data model
  for modules, executables, stray and standalone dependencies, and choices with
  their candidates. Convert it to and from the
  [designed JSON format](../../design/registry-format.md), including the format
  version. **Only do this in memory.** This step does not read or write files.
  Return errors for invalid data and unknown formats. Test each example in the
  design that does not need packages. Add a property test that checks that
  converting to JSON and back changes nothing.
- [ ] 3I7: **Restrict file access** (3D5, 3D6, 3D8, 3D11; after 3I6). Implement
  3D11's design. Test paths with `..`, symbolic links, the parents of new files,
  and a missing directory. Each refused operation must leave all files unchanged.
- [ ] 3I2: **Reliable storage** (3D3, 3D5, 3D6, 3D8; after 3I1, 3I7). Load and
  save the registry at a path given by the caller, and return errors instead of
  crashing (problem 8). Protect files from partial writes and simultaneous
  changes. Handle paths consistently (problem 4). Never overwrite a file with
  invalid contents or an unknown format. Test failures, simultaneous changes, and:
    - saving and loading again, also after a registry has been loaded and saved;
    - a path that is a directory, also when it is called `registry.json`, and a
      missing path without an extension, following 3D6's rule (R3). Check for the
      right error, and that nothing changes when saving fails;
    - a file in an unknown format, which must stay the same.
- [ ] 3I3: **Registry rules** (3D5, 3D7, 3D8; after 3I1, 3I2). Enforce the
  [rules](../../design/registry-format.md#rules-for-a-consistent-registry),
  except those for packages. Include removing and renaming modules, identifiers
  shared by modules with different source paths, and several entries for one file
  (problem 5). Avoid problems 10 to 12 of the
  [refactor branch](../problems.md#missing-or-incorrect-behaviour). Test each
  rule, and add a property test that checks that the rules still hold after any
  series of operations. Also load the registry again after adding and after
  removing an item, and check that each change was saved. If there is a function
  that finds a module by its location, test it too (R4).

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
