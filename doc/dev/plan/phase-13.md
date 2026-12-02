# Phase 13: the central cache

This phase downloads versions of packages into the central cache. It has no
design steps or design check, because [phase 10](phase-10.md) designs it. The
steps are a starting point, which phase 10 revises. It adds a *Done when* to each
step. Tests only use temporary local repositories, also as remotes.

- [ ] 13I1: **Layout and locking** (phase 10; after 3I7). Create the cache at a
  path given by the caller, and keep processes that use it at the same time apart.
  An entry is only visible when it is complete. Test simultaneous use and an
  interrupted write.
- [ ] 13I2: **Listing versions** (phase 10; after 13I1). Get the versions of a
  package from the tags of its Git repository, without downloading the
  repository. Test tags that are not versions.
- [ ] 13I3: **Downloading a version** (phase 10; after 13I2). Download the source
  code of one version into the cache, and check its commit. Test a version that is
  already in the cache, a missing tag, a tag that was moved, and a failed
  download, which must leave no entry behind.
- [ ] 13I4: **Dependencies from Git and from a path** (phase 10; after 13I3,
  12I1). Support `git = "…"` and `path = "…"` in the configuration file.
- [ ] 13I5: **Managing the cache** (phase 10; after 13I3). The commands that show
  and remove entries in the cache.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
