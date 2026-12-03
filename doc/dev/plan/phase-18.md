# Phase 18: editing dependencies

This phase adds commands that add and remove dependencies in `KnapSaC.toml`, as
`cargo add` and `cargo remove` do. It needs a design change first, because the
design says that people write `KnapSaC.toml` and that KnapSaC never changes it.

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

**The commands:** `knapsac add` and `knapsac remove`, perhaps as
`knapsac package add` and `knapsac package remove`. They accept dependencies
from the [index](../../design/package-index.md), from Git and from a path, as
`KnapSaC.toml` does.

**Keeping the file:** the commands keep the comments and layout of
`KnapSaC.toml`. This is why KnapSaC reads it with `toml_edit`.

**The design change:** the [lock file page](../../design/versions-and-lock-file.md)
says that KnapSaC never changes `KnapSaC.toml`, and the
[rationale](../../design/rationale.md#separate-configuration-and-lock-files)
says that people write it. Both change, and the
[command-line page](../../design/command-line-interface.md#commands) gets the
new commands.

**Open questions:** which version requirement `add` writes when none is given,
whether both commands change the lock file at once, as in Cargo, and what
happens when a dependency is added twice or removed while it is not there.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 18I1: **`knapsac add`** (this phase's design; after 12I1, 14I3, 16I2). Add a
  dependency to `KnapSaC.toml` as the design describes.
- [ ] 18I2: **`knapsac remove`** (this phase's design; after 18I1). Remove a
  dependency from `KnapSaC.toml` as the design describes.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
