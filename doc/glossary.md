# Glossary

The terms that the documents use, each in a line or two, with a link to where
it is defined. A new term goes here when a design brings it.

> **The design is being replaced** ([phase 10](dev/plan/phase-10.md)). The
> terms of the new design that are already decided are listed first. The
> [terms of the previous design](#terms-of-the-previous-design) disappear when
> phase 10 rewrites the design pages.

## General terms

- **Symbol**: a building block of source code that can be exported and reused,
  such as a function ([concepts](design/concepts-and-terminology.md#general-terms)).
- **Module**: a language construct that groups related symbols and can be
  used in other source code. KnapSaC assumes that one source file is one module
  ([concepts](design/concepts-and-terminology.md#general-terms)).
- **Library**: one or more modules in a form that can be distributed, such as
  the result of compiling them
  ([concepts](design/concepts-and-terminology.md#general-terms)).
- **Repository**: a Git repository with modules and metadata
  ([concepts](design/concepts-and-terminology.md#general-terms)).
- **Package**: a collection of modules in a repository, with build information
  and dependencies
  ([concepts](design/concepts-and-terminology.md#general-terms)).
- **Developer, maintainer**: the developer uses packages; the maintainer
  supplies one. One person can be both
  ([concepts](design/concepts-and-terminology.md#general-terms)).
- **`sac2c`**: the SaC compiler.
- **`sac2crc`**: the configuration file in which `sac2c` finds modules such as
  the standard library. In the previous design, this is the *fallback
  mechanism* ([concepts](design/concepts-and-terminology.md#knapsac-terms)).

## Terms of the new design

Decided in [phase 10](dev/plan/phase-10.md); the design pages do not describe
them yet.

- **`KnapSaC.toml`**: the configuration file, written by people. It declares a
  package and its dependencies.
- **`KnapSaC.lock`**: the lock file, written by KnapSaC. It stores the exact
  version and commit of every package in a build.
- **Version**: a Git tag such as `v1.2.3`.
- **Version requirement**: which versions of a dependency are allowed, with
  Cargo's meaning: `"1.2"` means `^1.2`, and `=` gives an exact version.
- **Central cache**: one place on the machine that holds the source code and
  the builds of dependencies, so that every project can reuse them.
- **Package index**: one file on the SaC website that lists packages and the
  locations of their Git repositories
  ([long-term direction](design/limitations-and-future-work.md#long-term-direction)).
- **Git and path dependencies**: dependencies given with `git = "…"` or
  `path = "…"` instead of through the package index.

## Terms of the previous design

- **Registry**: the single JSON file on the user's machine that holds
  everything KnapSaC knows ([registry format](design/registry-format.md)).
- **Item**: a standalone module or an executable in the registry
  ([concepts](design/concepts-and-terminology.md#knapsac-terms)).
- **Stray, standalone and package module**: the three
  [kinds of module](design/concepts-and-terminology.md#kinds-of-module).
- **Executable**: like a standalone module, but it cannot be a dependency
  ([concepts](design/concepts-and-terminology.md#executables)).
- **Manifest**: the thesis's generated file with a package's information,
  replaced by the configuration file and the lock file
  ([packages and versioning](design/packages-and-versioning.md#manifest)).
- **Backend**: a plugin for one language's compiler interface
  ([compiler integration](design/compiler-integration.md#backends)).
- **KnapSaC root**: the directory that holds downloaded packages
  ([concepts](design/concepts-and-terminology.md#knapsac-terms)).
