# Phase 3: foundation

This phase builds the data model and reliable storage for the registry.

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
  converted? Must the current commands keep working? Step 2I4 only settles
  whether they are used until they are replaced.
- **Registry format.** How should package module dependencies be stored? How are
  locks, format versions and paths handled? See the
  [gaps](../../design/registry-format.md#gaps-and-contradictions).

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 3I1: **Data model** (this phase's design; after 2I1). Port the registry,
  modules and dependencies from `module_deps_refactor_2`. Use the
  [designed JSON format](../../design/registry-format.md), including versions in
  package dependencies. Follow the decision about existing data. Add tests for
  loading and saving each example in the design.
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
