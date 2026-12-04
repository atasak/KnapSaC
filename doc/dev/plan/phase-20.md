# Phase 20: build scripts

This phase lets a package compile its own C code before `sac2c` builds it, as
a build script does in Cargo. Many SaC modules link against C files that must
be compiled first. It comes from the user's own review points.

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

**Custom build scripts.** A package can say how its C files are compiled, so
that KnapSaC builds them before the package's modules, both in the project and
for a dependency in the [central cache](../../design/central-cache.md). The
objects are then linked through `#pragma linkobj` and `#pragma linkwith`, which
`sac2c` looks up as the
[design](../../design/sac-compiler-integration.md#how-sac2c-finds-objects)
describes.

**The SaC FFI.** The SaC tutorial, in `target/claude/tutorial.pdf`, explains how
SaC's foreign function interface works and how to use it. The design builds on
it, and describes what a package needs from KnapSaC for it.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
