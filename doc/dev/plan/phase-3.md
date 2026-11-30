# Phase 3: foundation

This phase builds the data model and reliable storage for the registry. It is
the first phase that changes what KnapSaC does. It therefore also fixes the known
failures in the checks and, where needed, the problems in the current commands.

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

Points for the design steps:

- **Newer code.** Is there any newer code, for KnapSaC or `sac2c`, that should be
  used? The thesis describes
  [features that are not here](../README.md#the-thesis-compared-with-the-code).
  Settle this before choosing how to use the branch. Phase 6 also needs the
  answer.
- **The refactor branch** (after *Newer code*). How should
  `module_deps_refactor_2` be used? The
  [recommendation](../roadmap.md#recommendation) is to port the useful parts in
  small steps. The steps below assume this. With another option, the work still
  applies, but the starting code differs. If the branch is merged, do not release
  or use its Git operations before the matching steps in phase 5 are done.
- **Existing data and commands.** Must existing registries and manifests be
  converted? Must the current commands keep working? Will they be used before
  they are replaced, or should `add` and `download` be disabled? Needed for 2I2
  and 2I4. If problems 3 to 8 are not fixed in the current commands, the new code
  must avoid them. When is each current command removed, how does the program
  keep compiling until then, and what happens to `initialize`? The steps assume
  that the new data model is built next to the old one, and that 4I5 replaces all
  current commands at once (R16). `download` is then not available until 5I7. If
  that is a problem, change the steps. Each answer needs a matching step.
- **Registry format.** How should package module dependencies be stored? How are
  locks, format versions and paths handled? See the
  [gaps](../../design/registry-format.md#gaps-and-contradictions).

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
- [ ] 3I5: **Update `git2`** (after 2I1, 3I4; R6). Update it from 0.14.4 to
  0.21.0, or a newer version if there is one. Read the release notes first. Also
  read the advisories for CVE-2024-24575 and CVE-2024-24577, and record whether
  they affect KnapSaC. According to its changelog, `git2` 0.18.2 fixed them by
  updating `libgit2`. Since 0.21.0, HTTPS and SSH are off by default. Enable
  HTTPS, and ask the user whether SSH is needed. Test cloning and finding
  repositories with temporary local repositories. Ask the user before any test
  over HTTPS, because it needs the network. *Done when:* the tests pass, the
  program is built with HTTPS, and the result for both advisories is in
  [Known problems](../problems.md).
- [ ] 2I2: **Safe `manifest.json`** (this phase's design; after 2I1). Stop `add`
  and `download` from overwriting the file
  ([problem 1](../problems.md#1-add-and-download-overwrite-manifestjson)). Never
  replace a file that is not a valid KnapSaC manifest, and keep the contents of
  one that is. Check everything before writing. If the design disables `add` and
  `download`, do that instead. *Done when:* tests cover a new file, a KnapSaC
  manifest, another tool's file, a downloaded manifest, a failed save, and a
  directory that is not a repository but is inside one (R1). In that last case,
  nothing changes in the parent repository, and no manifest is created there. If
  the commands are disabled, tests show that they change nothing.
- [ ] 2I4: **Other problems in the current commands** (this phase's design; after
  2I1, 2I2). If the design says that the current commands will be used before
  they are replaced, split this step and fix
  [problems 3 to 8](../problems.md#confirmed-defects), with a test for each. If
  not, record in the steps for the new code which of these problems each one must
  avoid. *Done when:* the fixes are tested, or the later steps name the problems.
- [ ] 3I1: **Data model** (this phase's design; after 2I1). Port the registry,
  modules and dependencies from `module_deps_refactor_2`. Use the
  [designed JSON format](../../design/registry-format.md), including versions in
  package dependencies. Follow the decision about existing data. **Build this
  next to the old data model** (R16). In this phase, the program keeps using only
  the old one. Old and new code must never use the same registry file. Add tests
  for loading and saving each example in the design.
- [ ] 3I2: **Reliable storage** (this phase's design; after 3I1). Keep the
  registry path configurable, and return errors instead of crashing. Protect
  files from partial writes and simultaneous changes. Handle paths consistently.
  Test failures and simultaneous changes.
- [ ] 3I3: **Registry rules** (this phase's design; after 3I1). Enforce the
  [rules](../../design/registry-format.md#rules-for-a-consistent-registry).
  Include removing and renaming modules, and identifiers shared by modules with
  different source paths. Test each rule.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
