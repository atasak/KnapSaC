# Phase 3: foundation

This phase builds the data model and reliable storage for the registry. It is
the first phase that changes what KnapSaC does. It therefore also fixes the known
failures in the checks and, where needed, the problems in the current commands.

- [x] **Design steps** (*Steps and phases* in doc/dev/claude.md).

Each design step also revises the implementation steps that it affects, in this
phase and later ones.

- [x] 3D1: **Newer code** (stands alone). Is there any newer code, for KnapSaC or
  `sac2c`, that should be used? The thesis describes
  [features that are not here](../README.md#the-thesis-compared-with-the-code).
  Phase 6 also needs the answer. **Answer:** the user asked, and there is no
  newer code. Nothing has to be compared before 3D2.

- [ ] 3D9: **The overall design** (3D1). Go over the whole design with the user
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
      from this? 3D2 still decides how the branch is used, and 3D3 what happens
      to the current commands.
    - **The path from the current code to that design.** Do the phases, their
      order and the open steps still fit? File paths are part of 3D5.

  Then discuss *For the design of phase 3* in
  [unplanned work](../unplanned-work.md#for-the-design-of-phase-3), and give each
  point a place in the plan, or reject it. Only decide where it belongs, not its
  details. Restricting file access needs a design step and an implementation
  step. 2I2 and every other step that changes how files are written must depend
  on that implementation step. *Done when:* the user agrees with the description
  of all three topics in the design and development pages, the plan matches it,
  and no points are left in that section.
- [ ] 3D2: **The refactor branch** (3D1, 3D9). How should `module_deps_refactor_2` be
  used? If it is ported, which parts? The
  [recommendation](../roadmap.md#recommendation) is to port the useful parts in
  small steps. The steps below assume this. With another option, the work still
  applies, but the starting code differs. If the branch is merged, do not release
  or use its Git operations before the matching steps in phase 5 are done. *Done
  when:* the chosen option is in [The refactor branch](../roadmap.md), and the
  implementation steps match it.
- [ ] 3D3: **Existing data and commands** (3D2). Must existing registries and
  manifests be converted? Must the current commands keep working? Will they be
  used before they are replaced, or should `add` and `download` be disabled?
  Needed for 2I2 and 2I4. If problems 3 to 8 are not fixed in the current
  commands, the new code must avoid them. When is each current command removed,
  how does the program keep compiling until then, and what happens to
  `initialize`? The steps assume that the new data model is built next to the old
  one, and that 4I5 replaces all current commands at once (R16). `download` is
  then not available until 5I7. If that is a problem, change the steps. *Done
  when:* each answer has a matching implementation step, including 4I5.
- [ ] 3D4: **Registry contents** (3D2, 3D3). How are the dependencies of package
  modules stored? How is the format version stored, and how are old, newer and
  unknown formats handled? Which key should Figure 50 use? See the
  [gaps](../../design/registry-format.md#gaps-and-contradictions). This step only
  decides how package identifiers and versions are stored. Their meaning is part
  of *Identity and versions* in [phase 5](phase-5.md). *Done when:* the
  registry format describes this, and its gaps on these topics are removed.
- [ ] 3D5: **Paths** (3D4). How are relative paths, `..`, symbolic links, and
  missing or moved files handled? What about paths that JSON cannot represent?
  Include the path of the registry itself. *Done when:* the registry format
  describes this, and its gap about paths is removed.
- [ ] 3D6: **Reliable storage** (3D3, 3D4, 3D5). Decide the registry's file name
  and location, how it is locked and written, and how corrupt files are handled.
  A lock must cover reading, changing and writing the file. Processes that reach
  the same registry by different paths, such as through a symbolic link, must use
  the same lock. Library code always gets the path from its caller. *Done when:*
  the registry format describes this, and its gap about file handling is removed.
- [ ] 3D7: **Registry rules** (3D4, 3D5). What happens to dependencies when a
  module is removed or renamed? A renamed module's new identifier may already be
  a key in the same `dependencies` object, and the source code may still use the
  old one. How do modules with the same identifier but different source paths
  work? When is each rule checked? The output and exit codes of the commands are
  part of *Command behaviour* in [phase 4](phase-4.md). *Done when:* the
  [rules](../../design/registry-format.md#rules-for-a-consistent-registry) give
  the answers, and 3I3 and 4I1 match them.
- [ ] 3D8: **Structure and tests of the new code** (3D2, 3D3, 3D4, 3D5, 3D6,
  3D7). Where does the new code go, next to the old code? Which error types and
  identifier types does it use? Choose the library for property tests, as the
  [conventions](../conventions.md#tests) require, and add an implementation step
  for it before 3I1. Update the dependencies of 3I1 to 3I3 to match. *Done when:*
  the development pages describe these decisions, and each open implementation
  step in this phase has the right dependencies and a *Done when*.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 3I4: **Known failures in the checks** (after 2I1). Fix the
  [known failures](../procedures/all-checks.md#known-failures) without changing
  what the program does. Format the code, and fix the two Clippy warnings in
  `src/lib/src/utils.rs` and the link to `Package` in `src/lib/src/module.rs`. In
  `src/tool/src/options.rs`, the comments are also the help text. Do not change
  them. Allow the three kinds of `rustdoc` warnings there, with a comment that
  explains why. Remove *Known failures* from the procedure, and the references to
  it. *Done when:* formatting, Clippy and API documentation pass, all tests pass,
  and the help is the same as before.
- [ ] 3I5: **Update `git2`** (after 2I1, 3I4; R6, and R7, R9 and R12 from phase 2).
  Update it from 0.14.4 to 0.21.0, or a newer version if there is one, in both
  `src/lib` and `src/test_support`. Read the release notes first. In 0.21.0, many
  functions that return text now return a `Result`. Do not hide these errors. Also
  read the advisories for CVE-2024-24575 and CVE-2024-24577, and record whether
  they affect KnapSaC. According to its changelog, `git2` 0.18.2 fixed them by
  updating `libgit2`. Since 0.21.0, HTTPS and SSH are off by default. Enable
  HTTPS, and ask the user whether SSH is needed. Test cloning and finding
  repositories with temporary local repositories. Ask the user before any test
  over HTTPS, because it needs the network. In `src/test_support`:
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

  *Done when:* the tests pass, including the new ones, both packages use the same
  version of `git2`, the program is built with HTTPS, the result for both
  advisories is in [Known problems](../problems.md), and the conventions and
  comments describe the results of the checks of libgit2.
- [ ] 2I2: **Safe `manifest.json`** (3D3; after 2I1). Stop `add`
  and `download` from overwriting the file
  ([problem 1](../problems.md#1-add-and-download-overwrite-manifestjson)). Never
  replace a file that is not a valid KnapSaC manifest, and keep the contents of
  one that is. Check everything before writing. If the design disables `add` and
  `download`, do that instead. *Done when:* tests cover a new file, a KnapSaC
  manifest, another tool's file, a downloaded manifest, a failed save, and a
  directory that is not a repository but is inside one (R1). In that last case,
  nothing changes in the parent repository, and no manifest is created there. If
  the commands are disabled, tests show that they change nothing.
- [ ] 2I4: **Other problems in the current commands** (3D3; after 2I1, 2I2).
  If the design says that the current commands will be used before they are
  replaced, split this step and fix
  [problems 3 to 8](../problems.md#confirmed-defects), with a test for each. If
  not, record in the steps for the new code which of these problems each one must
  avoid. *Done when:* the fixes are tested, or the later steps name the problems.
- [ ] 3I1: **Data model** (3D2, 3D3, 3D4, 3D5, 3D8; after 2I1). Port the registry,
  modules and dependencies from `module_deps_refactor_2`. Use the
  [designed JSON format](../../design/registry-format.md), including versions in
  package dependencies. Follow the decision about existing data. **Build this
  next to the old data model** (R16). In this phase, the program keeps using only
  the old one. Old and new code must never use the same registry file. Add tests
  for loading and saving each example in the design.
- [ ] 3I2: **Reliable storage** (3D2, 3D5, 3D6, 3D8; after 3I1). Keep the
  registry path configurable, and return errors instead of crashing. Protect
  files from partial writes and simultaneous changes. Handle paths consistently.
  Test failures and simultaneous changes.
- [ ] 3I3: **Registry rules** (3D2, 3D5, 3D7, 3D8; after 3I1). Enforce the
  [rules](../../design/registry-format.md#rules-for-a-consistent-registry).
  Include removing and renaming modules, and identifiers shared by modules with
  different source paths. Test each rule.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
