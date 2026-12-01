# Phase 9: backends as dynamic libraries

This phase lets the program load
[backends](../../design/compiler-integration.md#backends) as dynamic libraries,
with a stable interface. It needs [phase 5](phase-5.md), but not
[phase 8](phase-8.md), so it can be moved to before that phase.

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

Points for the design steps:

- **The stable interface** (3D8). Is 3D8's choice still right, now that the trait
  has been used? Check whether the crates that it compared have changed. Then
  design the interface, including its version, memory, errors and panics.
- **Finding and loading backends** (3D8, 3D11). From which location may backends
  be loaded, and how does the user set it up? Work out 3D8's decisions about
  finding and choosing backends, and follow 3D11's decisions about file access.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 9I1: **Load backends** (this phase's design; after 5I10). Add the stable
  interface, and build the SaC backend as a dynamic library. Test the backend
  both compiled in and loaded, and check that the results are the same. Also test
  a wrong interface version, a missing or invalid library, errors and panics in a
  backend, and a library outside the allowed location.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
