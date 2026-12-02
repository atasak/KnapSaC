# The configuration file

> **Outline.** Step 10D3 designs this page.

`KnapSaC.toml` describes a package. People write it, and it is in Git.
KnapSaC changes it only when asked to, and keeps everything else in it. The
versions that are actually used are in the
[lock file](versions-and-lock-file.md).

## To design

- The package's name and version.
- Its modules, or how KnapSaC finds them. `sac2c` treats a file that starts with
  `module` or `class` as a module.
- Its executables.
- Its dependencies: from the [package index](package-index.md), from Git with
  `git = "…"`, and from a path with `path = "…"`. Each has a version requirement
  (see [versions](versions-and-lock-file.md)).
- Whether build modes and options for `sac2c` are in the first version, or stay
  in [unplanned work](../dev/unplanned-work.md#later-features).
- Whether a project has to be a package, and how a workspace with several
  packages works, if at all.
- `knapsac new`.
