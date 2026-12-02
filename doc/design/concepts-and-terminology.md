# Concepts and terminology

This page defines the terms used in the rest of the Design section. KnapSaC
calls itself a *dependency manager* rather than only a package manager, because
a dependency does not have to be a package (thesis ch. 7, p. 33).

## General terms

| Term | Meaning | Thesis |
|---|---|---|
| Symbol | An elementary building block of source code that can be exported and reused, such as a function. | §2.1.1 |
| Module | A language construct that groups related symbols and can be included in other source code. KnapSaC assumes that a source file represents a module. | §2.1.2, §7.3 |
| Library | One or more modules in a distributable form, used at build time (static) or loaded at run time (dynamic). In a compiled language, the product of compiling modules. | §2.1.3, §2.1.6 |
| Repository | A directory tree under version control. It contains modules and metadata, and possibly libraries. In KnapSaC this means a Git repository, not a package registry. | §2.1.4, §7.1.3 |
| Package | A layer around a repository: a collection of modules, possibly libraries, with build information and information about dependencies. | §2.1.5 |
| Developer | The party that *consumes* packages. | §2.2 |
| Maintainer | The party that *supplies* a package. One person can have both roles. | §2.2 |

Figure 1 (p. 6) shows how the first five relate:

```mermaid
flowchart LR
    Package -- contains --> Module
    Repository -- contains --> Module
    Library -- contains --> Module
    Module -- contains --> Symbol
    Package -. may contain .-> Library
    Repository -. may contain .-> Library
```

## KnapSaC terms

| Term | Meaning | Thesis |
|---|---|---|
| Registry | The single JSON file on the user's machine that holds everything KnapSaC knows. It is local, not an online package index. See [Registry format](registry-format.md). | §8.1 |
| Item | An entry under `items` in the registry: a standalone module or an executable. The thesis also uses the word more broadly; see [below](#gaps-and-contradictions). | §8.1 |
| Managed | Recorded as something that can have dependencies of its own. Standalone modules, executables and package modules are managed. Stray modules are not. | §7.1 |
| Source path | The absolute path to a source file. It uniquely identifies a standalone module or an executable. | §7.1.2, App. B |
| Output location | The directory that holds the build artifacts. It is stored as `output_path`. | §7.1.1, §8.1 |
| Package root | The root directory of a package's local Git repository. | §7.1.3 |
| KnapSaC root | The directory that holds downloaded packages. | App. B.12 |
| Manifest | In the thesis, a generated file in the package root that stores the package's information in its repository. KnapSaC replaces it with a configuration file and a lock file. See [Packages and versioning](packages-and-versioning.md#manifest). | §7.4.3, App. B.10 |
| Lock file | A file that KnapSaC writes, with the exact versions and source code of all package dependencies of a project or package. | Not in the thesis |
| Configuration file | A file that people write, with information about a package, and later about how to build a project. | Not in the thesis |
| Package index | An online source that lists packages and the locations of their Git repositories. This is [planned for later](limitations-and-future-work.md#long-term-direction). | Not in the thesis |
| Backend | A plugin that handles the compiler interface for one language. See [Compiler integration](compiler-integration.md#backends). | Not in the thesis |
| Fallback mechanism | The compiler's own way to find a module. For SaC, this is `sac2crc`. | §7.4.1, §10.1.2 |

## Kinds of module

There are three kinds of module, plus executables (§7.1, pp. 33–34).

| | Stray module | Standalone module | Executable | Package module |
|---|---|---|---|---|
| Managed | No | Yes | Yes | Yes |
| Identified by | Identifier and output location | Source path | Source path | Package identifier, module identifier and version |
| Has an identifier | Yes | Yes, not necessarily unique | No | Yes, unique within its package |
| Dependencies recorded | No | Yes | Yes | Yes |
| Can be a dependency | Yes | Yes | **No** | Yes |
| Versioned | No | No | No | Yes, through its package |
| Stored | Only inside the dependency that refers to it | `items` | `items` | In its package, under `packages` |

### Stray modules

A stray module is one about which KnapSaC knows just enough to use it as a
dependency: its identifier and its output location (§7.1.1). "Stray" means that
it has no proper place in dependency management, not that it is out of control
(footnote 24). The thesis heading also calls these *leaf* or *atomic* modules.

### Standalone modules

A standalone module is managed as it is, without being part of a package
(§7.1.2). KnapSaC records its identifier, output location, source path and
dependencies. Two standalone modules may have the same identifier, because their
source paths tell them apart.

### Executables

An executable is like a standalone module, but has no identifier. It can have
dependencies, but it cannot be searched for or used as a dependency (§7.1.2).
In the registry, the missing identifier is the only difference between the two
(§13.3.1).

### Package modules

A package module belongs to exactly one package, and a package can have several
(§7.1.3). KnapSaC records:

- its sub-path, which gives the absolute source path when joined to the package
  root;
- its identifier, which must be unique in combination with the package
  identifier.

**A package module may depend only on other package modules.** The
reproducibility and safety of packages rely on this rule (§7.1.3, §7.4.3,
§7.5.2). Standalone modules and executables have no such restriction: Figure 51
shows a standalone module that depends on a package module.

## Packages

A package is a versioned collection of package modules and is closely tied to a
Git repository (§7.1.3). It has an identifier, a package root, a version, a list
of modules and, if possible, build information. It must always contain at least
one package module, so an empty package cannot be registered (§7.2.1).

## Gaps and contradictions

- **"Item" has two meanings.** In §8.1, `items` holds only standalone modules and
  executables. §7.2.1 and footnote 42 (B.5) also use "item" for package modules,
  and §7.2.1 sometimes includes packages. This book uses the §8.1 meaning.
- **What packages may depend on.** The general definition in §2.1.5 lets a
  package depend on "packages and/or modules". The KnapSaC design in §7.1.3 is
  stricter, and this book follows it.
- **Purpose of the module identifier.** §7.1.3 says that a package module's
  identifier can be used to locate the *package* online. The examples use the
  package's remote location for that. They use the module identifier only to
  select a module.
- **Output location of package modules.** §7.1.3 does not list one, but every
  package example in §8.1 and Appendix B stores an `output_path`.
