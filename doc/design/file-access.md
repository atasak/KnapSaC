# Restricted file access

> **Outline.** Step 3D11 designs this page.

By default, KnapSaC can only use files in a temporary directory that is given
explicitly, so that tests never touch real files. A Cargo feature turns this off
for real use.

## To design

- The Cargo feature `real-directories`, and why it cannot be combined with
  `test`, `doctest` or `debug_assertions`.
- What the library checks before each operation: the resolved paths, the
  repository root that Git finds, and that remotes are local and in the
  directory.
- How this applies to the [central cache](central-cache.md), the network and
  `sac2c`, which uses files without these checks.
