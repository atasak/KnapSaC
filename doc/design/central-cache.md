# The central cache

> **Outline.** Step 10D4 designs this page.

One cache on the machine holds the source code and the builds of dependencies,
so that every project can reuse them. It can hold several versions of each
package, and several builds of each version.

## To design

- Its location, and its layout for the source code of several versions, with
  room for several builds of each version.
  [Building and running](building-and-running.md) decides what identifies a
  build.
- How KnapSaC lists the versions of a package, for example with
  `git ls-remote --tags`, and downloads one version, for example with a shallow
  fetch of one tag. It must work at least with GitHub and GitLab.
- Whether KnapSaC runs `git` or uses a library.
- How processes that use the cache at the same time are kept apart, and how a
  failed download or build is cleaned up.
- How old entries are removed, and how a changed tag is detected (see
  [versions](versions-and-lock-file.md)).
