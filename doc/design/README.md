# Design overview

This section is the **source of truth** for the design of KnapSaC. KnapSaC is a
package manager and build system for SaC, the programming language Single
Assignment C. It works like Cargo does for Rust.

> **This design is being written.** [Phase 10](../dev/plan/phase-10.md) designs
> each topic in its own step. Pages that a step has not filled in yet are
> outlines. Where a page and the decisions in phase 10 differ, the decisions
> take precedence.

KnapSaC started from Job Cuppen's master's thesis, *Language-Agnostic Dependency
Management* (version of 6 June 2023). The thesis is background, and you do not
need to have read it. The [rationale](rationale.md#differences-from-the-thesis)
says briefly how this design differs from it. References such as "§7.1.3" are to
sections of the thesis.

## The design in brief

A developer describes a package in `KnapSaC.toml`: its name, its library and
executables, and its dependencies. `knapsac build` chooses a version of each
dependency, records the choice in `KnapSaC.lock`, downloads and builds what is
missing, and then calls `sac2c` with the locations of the builds.

```mermaid
flowchart TB
    dev["developer"]
    subgraph project["project"]
        toml["KnapSaC.toml<br/>(written by people)"]
        lock["KnapSaC.lock<br/>(written by KnapSaC)"]
        src["SaC source code"]
    end
    knapsac["KnapSaC"]
    index["package index<br/>(one file on the SaC website)"]
    remotes["Git repositories<br/>(GitHub, GitLab, ...)"]
    cache["central cache<br/>(source code and builds)"]
    sac2c["sac2c"]

    dev -- "knapsac build, run, update" --> knapsac
    knapsac -- reads --> toml
    knapsac -- "reads and writes" --> lock
    knapsac -- "package locations" --> index
    knapsac -- "tags and source code" --> remotes
    knapsac -- "fills and uses" --> cache
    knapsac -- "calls with -T, -L, -o, -olib" --> sac2c
    sac2c -- reads --> src
    sac2c -- "reads and writes builds" --> cache
```

The main ideas are:

- **KnapSaC calls `sac2c`, and `sac2c` does not call KnapSaC**, as Cargo calls
  `rustc`. KnapSaC passes the locations of the dependencies' builds as options.
  The first version needs no changes to `sac2c`.
- **`sac2c`'s options are KnapSaC's options,** with one dash, and KnapSaC's own
  have two. KnapSaC knows them all from a table that it takes from `sac2c`'s
  source code, and a project can name sets of them as profiles.
- **Every dependency is a package.** A package is a directory with a
  `KnapSaC.toml`, usually in a Git repository. Modules that `sac2c` finds
  through `sac2crc`, such as the standard library, keep working without being
  declared.
- **Versions work as in Cargo.** Versions are Git tags such as `v1.2.3`, and
  version requirements have Cargo's meaning.
- **A build uses one version of each package**, because SaC cannot use two
  modules with the same name. If that is not possible, the build fails with a
  clear error.
- **People write the configuration file, and KnapSaC writes the lock file.** The
  lock file stores the exact version and commit of every package, so a build
  can be repeated. Versions never change without the developer's consent.
- **One central cache** holds the source code and builds of dependencies, so
  that every project can reuse them.
- **The package index** only maps names of packages to their Git repositories.
  Dependencies can also come directly from Git or from a path.

## Concepts

- **Module**: a SaC file that starts with `module` or `class`. `sac2c` knows a
  module only by its name.
- **Program**: a SaC file that is not a module. It is built into an executable.
- **Package**: a directory with a `KnapSaC.toml`, in a Git repository or on
  this machine. One repository can hold several packages. A package contains
  a library, executables or both, and depends on other packages. See
  [the configuration file](configuration-file.md).
- **Library**: the modules of a package, from the files and directories that
  it lists. A package has at most one. A dependency on a package gives its
  library.
- **Executable**: a program of a package, which KnapSaC builds and runs.
- **Project**: the package that a developer works on, in its own directory.
  Every project is a package.
- **Version**: a Git tag of a package, and a **version requirement**: which
  versions of a dependency are allowed. See
  [versions and the lock file](versions-and-lock-file.md).
- **Developer, maintainer**: the developer uses packages; the maintainer
  supplies one. One person can be both (thesis §2.2).

The [glossary](../glossary.md) lists all terms.

## Pages

| Page | Contents |
|---|---|
| [Design rationale](rationale.md) | Goals, problems, requirements, decisions, and the differences from the thesis |
| [The configuration file](configuration-file.md) | `KnapSaC.toml` and `knapsac init` |
| [Versions and the lock file](versions-and-lock-file.md) | `KnapSaC.lock`, choosing versions, conflicts and `knapsac update` |
| [The central cache](central-cache.md) | Where source code and builds of dependencies are kept, and how they are downloaded |
| [The package index](package-index.md) | The file on the SaC website that lists packages |
| [Building and running](building-and-running.md) | How packages and projects are built with `sac2c`, `knapsac build` and `knapsac run` |
| [Options for `sac2c`](sac2c-options.md) | Which options of `sac2c` KnapSaC accepts, the table of options, profiles and `knapsac debug` |
| [The SaC compiler](sac-compiler-integration.md) | How `sac2c` finds modules, writes its output and links |
| [Command-line interface](command-line-interface.md) | All commands, their options, output and exit codes |
| [Restricted file access](file-access.md) | How KnapSaC and its tests are kept to the files they may use |

Start with the rationale. Before implementing something, also read **Gaps and
contradictions** on the relevant page, if it has one.
