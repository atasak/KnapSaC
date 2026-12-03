# Phase 19: more commands

This phase adds commands and an option that Cargo has and the first version of
KnapSaC does not.

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

**`knapsac tree`** shows the dependencies of the project, as locked in
`KnapSaC.lock`.

**`knapsac fetch`** downloads every locked dependency into the
[central cache](../../design/central-cache.md) without building it.

**`--offline`** makes every command work without the network: it uses only what
is in the cache, and fails when something is missing.

**`knapsac search`** searches the [package index](../../design/package-index.md).

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 19I1: **`knapsac tree`** (this phase's design; after 14I3).
- [ ] 19I2: **`knapsac fetch`** (this phase's design; after 14I3, 13I4).
- [ ] 19I3: **`--offline`** (this phase's design; after 19I2, 16I2).
- [ ] 19I4: **`knapsac search`** (this phase's design; after 16I1).

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
