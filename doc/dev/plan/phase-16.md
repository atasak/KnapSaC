# Phase 16: the package index

This phase lets dependencies refer to packages by name, through the package index
on the SaC website. It has no design steps or design check, because
[phase 10](phase-10.md) designs it. The steps are a starting point, which phase
10 revises. It adds a *Done when* to each step. Tests never use the real index or
the network.

- [ ] 16I1: **Reading the index** (phase 10; after 13I1). Download the index from
  a location given by the caller, keep a copy in the cache, and read it. Test an
  invalid index, a missing one, and working without the network with a copy.
- [ ] 16I2: **Dependencies from the index** (phase 10; after 16I1, 14I3). Find a
  package's repository through the index. Test a package that the index does not
  list.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
