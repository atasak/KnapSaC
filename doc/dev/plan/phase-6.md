# Phase 6: SaC

This phase connects `sac2c` to KnapSaC. `sac2c` is not in this repository.
**Choose a version and check it before changing anything.**

Change V is included because it is part of the thesis design, and the linker can
use the wrong library without it. The thesis *also* calls it future work (§13.1),
because it was not implemented. **Basic use in phases 4 and 5 does not depend on
it, but the [safety guarantees](../../design/dependency-resolution.md#safety)
do.**

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

Points for the design steps:

- **Check `sac2c`** (3D1). There is no newer code to use
  ([phase 3](phase-3.md)). Choose the version to use. Check it for
  [changes I to IV](../../design/sac-compiler-integration.md#overview), and
  compare its calls with KnapSaC's commands. This only involves reading, so it is
  part of the design work. It replaces task 4.1 from the original roadmap.
- **Compiling and linking.** How are package modules compiled? How exactly are
  libraries linked? Needed for 6I2 and 6I4. See the
  [gaps](../../design/sac-compiler-integration.md#gaps-and-contradictions).

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 6I2: **Changes I to IV** (this phase's design; after 4I4). Complete them
  where needed. Test with and without KnapSaC, and check that the `sac2crc`
  fallback works. Start with stray and standalone modules.
- [ ] 6I3: **SaC with package modules** (after 5I8, 6I2). Test SaC with package
  modules.
- [ ] 6I4: **Change V** (this phase's design; after 6I2). Implement
  [linking by absolute path](../../design/sac-compiler-integration.md#change-v-link-by-absolute-path).
  Test libraries with the same name on Linux and macOS, when linking and when
  running programs.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
