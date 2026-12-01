# Phase 6: SaC

This phase connects `sac2c` to KnapSaC, for stray and standalone modules. It comes
after [phase 4](phase-4.md) and before [phase 5](phase-5.md), and completes the
**first usable version** of KnapSaC. `resolve` is then used in practice before
packages are built on it. Package modules in SaC (6I3) are part of
[phase 8](phase-8.md). `sac2c` is not in this repository.

Change V is included because it is part of the thesis design, and the linker can
use the wrong library without it. The thesis *also* calls it future work (§13.1),
because it was not implemented. **Basic use does not depend on it, but the
[safety guarantees](../../design/dependency-resolution.md#safety) do.**

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

Points for the design steps:

- **Changes in `sac2c`** (3D10). Has `sac2c` changed since the version that 3D10
  checked? If so, choose which version to use, and check whether 3D10's answers
  still apply. Compare its calls with the commands from phase 4. This only
  involves reading, so it is part of the design work.
- **Linking** (3D10). How exactly are libraries linked? Needed for 6I2 and 6I4.
  See the
  [gaps](../../design/sac-compiler-integration.md#gaps-and-contradictions).

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 6I2: **Changes I to IV** (this phase's design; after 4I4). Complete them
  where needed, with the `resolve` operation. Test with and without KnapSaC, and
  check that what `sac2crc` finds is always one of the candidates. Only cover
  stray and standalone modules.
- [ ] 6I4: **Change V** (this phase's design; after 6I2). Implement
  [linking by absolute path](../../design/sac-compiler-integration.md#change-v-link-by-absolute-path).
  Test libraries with the same name on Linux and macOS, when linking and when
  running programs.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
