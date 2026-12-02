# Design rationale

This page explains why KnapSaC is designed as it is. The design itself starts at
the [overview](README.md).

## Goal

KnapSaC should become a **reliable package manager and build system for SaC
only, which works like Cargo does for Rust**. SaC developers should be able to
use packages from others, and maintainers to share theirs, without setting up
`sac2crc` entries or build scripts by hand.

The thesis had a wider goal: to separate dependency management from languages,
possibly as a step towards a standard (thesis §1.2, §1.3). KnapSaC was its proof
of concept. Support for other languages is no longer a goal, so KnapSaC can use
what it knows about SaC and `sac2c`.

## Problems to solve

The thesis names three problems (ch. 3), and requires safety (§6.5). They still
hold:

| Problem | Description | Thesis |
|---|---|---|
| Name clashes | Modules or packages can have the same name. `sac2c` knows a module only by its name, so it cannot tell which one is meant. The linker searches directories by name, so it may use a library from another directory. | §3.1, §9.4.1 |
| Versions | Packages change, and a developer must be able to say which versions work. SaC cannot use two versions of a module in one program, because they have the same name. | §3.2, §9.4.2 |
| Reproducibility | It must be possible to build the same source code later or on another machine, even if other packages are installed there. | §3.3 |
| Safety | Installing or updating something must never break a working project, and a dependency must never change without the developer's consent. | §6.5 |

## Requirements

The thesis identifies five features for a generic package manager (ch. 6). For
KnapSaC, they become:

| Requirement | What it means now | Thesis |
|---|---|---|
| Familiar for developers | The commands and files work like Cargo's, which many developers know. Projects without dependencies, and modules from `sac2crc`, keep working. | §6.2 |
| Few requirements for maintainers | A Git repository with a `KnapSaC.toml` and version tags. No server, account or upload step of its own. | §6.3.3 |
| Reproducible | The lock file records the exact version and commit of every package, so the same project uses the same source code everywhere. | §6.4.3 |
| Safe | Versions are chosen only when the developer asks for it, and a moved tag is detected. One project's build never changes what another project uses. | §6.5.3 |
| Specific to SaC | KnapSaC knows `sac2c`'s options, its search paths and its configuration. The thesis instead required independence of languages (§6.1.3). | §6.1.3 |

## Decisions

### KnapSaC calls `sac2c`

KnapSaC gets and builds the dependencies, and passes their locations to `sac2c`
with options such as `-T`, `-L`, `-o` and `-olib`, as Cargo does with `rustc`.
The first version needs no changes to `sac2c`.

- **Not chosen:** letting `sac2c` call KnapSaC to find each module, as in the
  thesis (ch. 10). That needed changes to `sac2c` in several phases, questions
  to the developer during a build, and a record of every choice.
- **Trade-off:** `sac2c` still searches by name. If two packages in one build
  contain a module with the same name, KnapSaC must detect it and fail, because
  `sac2c` cannot tell them apart. [Linking by absolute path](sac-compiler-integration.md#later-change-link-by-absolute-path)
  remains a possible later change to `sac2c`.

### Every dependency is a package

A dependency is a package from the index, from Git or from a path. Modules that
`sac2c` finds through `sac2crc`, such as the standard library, work without
being declared, as before.

- **Not chosen:** the thesis's *stray* and *standalone* modules, which are known
  only by a name, an output location or a source path on one machine (§7.1).
  They cannot be reproduced on another machine, and a change to them affects
  every program that uses them (§7.4, §7.5.1).
- **Trade-off:** to use someone else's module, it must be in a package, or
  `sac2c` must find it through `sac2crc`. A path dependency makes this simple for
  local code.

### Versions as in Cargo

Versions are Git tags such as `v1.2.3`. A dependency gives a version requirement
with Cargo's meaning: `"1.2"` means `^1.2`, and `=` gives an exact version.
KnapSaC chooses versions that fit all requirements and stores them in the lock
file.

- **Not chosen:** one exact version per dependency, with no required scheme, as
  in the thesis (§7.1.3). Exact versions make updates slow (§5.4), and two
  packages that ask for slightly different versions could never be used
  together, because SaC allows only one.
- **Trade-off:** maintainers must follow semantic versioning for the ranges to
  mean something. The thesis argued that no scheme can guarantee compatibility
  (§5.4). That is still true, but the lock file means that a wrong guess only
  matters when the developer updates.

### One version of each package per build

SaC treats modules with the same name as one module, whatever their version
(§9.2, §9.4.2). A build therefore uses one version of each package. If no
version fits all requirements, or two packages contain a module with the same
name, the build fails with a clear error.

- **Not chosen:** aliases, so that two versions could be used together. `sac2c`
  knows modules only by their name, and `use` and `import` have no syntax for
  aliases, so this would need large changes to `sac2c`.
- **Not chosen:** asking the developer to choose, as the thesis does for name
  clashes (§6.2.3). KnapSaC never guesses, and a build never stops for a
  question.

### Separate configuration and lock files

People write `KnapSaC.toml`. KnapSaC writes `KnapSaC.lock`, and changes the
versions in it only when the developer asks, for example with `knapsac update`
or by changing a requirement.

- **Not chosen:** the thesis's generated manifest, which holds everything and
  would overwrite what people add (§7.4.3).

### A central cache

One cache on the machine holds the source code and builds of dependencies, for
every project. It can hold several versions of a package, and several builds of
each version. A project's build never changes what another project uses;
[the cache page](central-cache.md) says how.

- **Not chosen:** the thesis's registry, one JSON file with every module on the
  machine, and a directory with a random name for each download (§8.1). Random
  names do not let KnapSaC recognize what is already there.

### Packages live in Git, and the index only finds them

The code of a package stays in its Git repository. KnapSaC uses the Git protocol,
so it works at least with GitHub and GitLab. The package index is one file on
the SaC website. It only maps a package's name to the location of its
repository, and versions come from the tags.

- **Not chosen:** a package server that stores the code, as crates.io does. It
  would need hosting, accounts and an upload step.
- **Consequence:** a tag can be moved. The lock file therefore stores the commit,
  and KnapSaC detects when a tag no longer points to it.

## Differences from the thesis

In brief, the new design keeps the thesis's problems and most of its
requirements, but not its mechanism:

| Thesis | KnapSaC now |
|---|---|
| Language-agnostic, with changes I to V to `sac2c` | SaC only, and no changes to `sac2c` in the first version |
| The compiler calls KnapSaC to resolve each module | KnapSaC calls `sac2c` with the locations of all dependencies |
| Stray, standalone and package modules, and executables as registered items | Packages only, plus what `sac2c` finds through `sac2crc` |
| The developer chooses between modules with the same name, and the choice is stored | One version of each package, and an error for clashing module names |
| One exact version per dependency; no scheme required | Cargo's version requirements on SemVer tags, and a lock file |
| A local registry and a generated manifest | `KnapSaC.toml`, `KnapSaC.lock` and a central cache |
| Commands to create, publish, upload and download packages | Cargo-like commands such as `init`, `build`, `run` and `update`; a new version is a tag in Git |

The thesis concludes that some degree of dependency management is possible
without changing a language's syntax, and calls KnapSaC a proof of concept
(ch. 12). This design keeps that property: SaC's syntax does not change.
