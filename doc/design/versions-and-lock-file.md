# Versions and the lock file

> **Outline.** Step 10D5 designs this page.

## Decided

- **Versions are Git tags** such as `v1.2.3`. A version requirement has Cargo's
  meaning: `"1.2"` means `^1.2`, and `=` gives an exact version.
- **`KnapSaC.lock` records the exact version and commit of every package** in a
  build: the project's own dependencies and all of theirs. KnapSaC writes it, and
  it is in Git. This replaces the thesis's manifest, which KnapSaC generated and
  which held everything (§7.4.3).
- **Dependencies never change without the developer's consent.** KnapSaC
  chooses new versions only when the developer asks for it, for example with
  `knapsac update`, or when the configuration file no longer fits the lock file.
  The thesis requires this too (§6.5.3).
- **A moved tag is detected.** A tag can be moved after a version was locked.
  Because the lock file stores the commit, KnapSaC notices when a tag no longer
  points to it, and does not silently use other source code.
- **A build uses one version of each package.** Several versions of a package
  can be in the [central cache](central-cache.md), but `sac2c` treats modules
  with the same name as one module, whatever their version (§9.2, §9.4.2). If no
  version fits all requirements, the build fails with a clear error. So does a
  build in which two packages contain a module with the same name. Wrapping a
  module in another module with a different name, which re-exports its symbols,
  is possible in SaC (§9.4.1), but KnapSaC does not do this.

## To design

- The fields of `KnapSaC.lock`, with examples.
- The format of tags, and what happens to tags that are not versions. A
  repository can hold several packages, so a tag such as `v1.2.3` could apply to
  all of them. Tags per package, such as `fft-v1.2.3`, avoid that.
- How versions are chosen, and when the lock file changes.
- What `knapsac update` does.
- How a conflict is reported, including two packages with a module with the same
  name, or a package with one of the compiler's own modules.
- Pre-release versions, and dependencies on a commit or branch.
