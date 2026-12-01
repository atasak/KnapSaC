# Design rationale

This page summarizes why KnapSaC is designed as it is. The design itself starts
at [Design](README.md). Where the thesis gives no reason for a choice, this page
says so.

## Goal

Package managers face similar problems, but most are tied to one language or
operating system. Developers therefore have to learn new commands and ways of
working for each one. The thesis investigates whether dependency management can
be separated from languages and operating systems, possibly as a step towards a
standard (thesis §1.2, §1.3). In the thesis, KnapSaC is a proof of concept and is
applied to SaC (chs. 8 and 10).

**KnapSaC now goes further than a proof of concept.** It should first become a
reliable tool for SaC developers and package maintainers. The core and its
interface stay independent of SaC. SaC-specific behaviour belongs in `sac2c` or
in KnapSaC's [backend](compiler-integration.md#backends) for SaC. Support for
another language or a standard for package management is not a goal for now.
Dependency resolution comes first. Later, KnapSaC should work more like Cargo. See
the [long-term direction](limitations-and-future-work.md#long-term-direction).

## Problems to solve

| Problem | Description | Thesis |
|---|---|---|
| Name clashes | Modules or packages can have the same name. A compiler cannot always tell which one is meant, and may stop or pick one arbitrarily. | §3.1 |
| Versions | A developer may need an old and a new version together. This causes name clashes between packages and between modules. | §3.2 |
| Reproducibility | It must be possible to recreate a configuration later or on another system, even if other packages are installed there. | §3.3 |

The design focuses on clashes between modules and between packages. Knowing how
a language handles clashes between *symbols* can reasonably be expected of its
users (§3.1.1).

## Requirements

Chapter 6 identifies five features for a generic package manager:

| Requirement | What it means for the design | Thesis |
|---|---|---|
| Language-agnostic | No changes to a language's syntax or parser. Changes to the rest of its compiler or interpreter are allowed. | §6.1.3 |
| Little impact on developers | Ask only when necessary, and remember the answer. Keep the interface simple, and don't require projects to become packages. | §6.2 |
| Few requirements for maintainers | Ideally, a maintainer only marks a state as working and makes it public. Avoid rules about versions, names, files, code structure or publishing. | §6.3.3 |
| Reproducible | Make it easy to recreate the exact same configuration, for example to investigate a bug or work together. | §6.4.3 |
| Safe | Never break a working configuration or use a changed dependency without the developer's involvement. | §6.5.3 |

## Decisions

### Let the compiler call KnapSaC

KnapSaC offers a general interface that people and compilers can use. A compiler
can handle most of the work, so developers only need to help when a choice is
unclear (§6.1.3, §7.2).

- **Not chosen:** changing a language's syntax or parser. That would conflict
  with the goal of being language-agnostic.
- **Not chosen:** a system of interchangeable package manager components, as in
  the MPM project. The thesis prefers one simple, generic interface (§11.2).
  KnapSaC's [backends](compiler-integration.md#backends) are different: they are
  plugins for a language's compiler. The core operations are not interchangeable.
- **Trade-off:** each compiler still needs changes to the parts that handle
  modules and linking, and must meet some
  [requirements](compiler-integration.md#requirements-for-the-toolchain) (§7.3).
- **No reason given:** the thesis lists command-line tools, C libraries and web
  APIs as options, but does not explain why it chose a command-line tool. It also
  gives no reason for using Rust or for separating the tool from its library.

### Support modules outside packages

KnapSaC manages standalone modules and can also refer to stray modules.
Existing projects and modules found by the compiler can therefore be used
without making packages first (ch. 7, §7.1).

- **Not chosen:** requiring every project to be a package. With npm and Nix,
  projects that want to use dependencies generally have to be adapted first, and
  Nix also requires learning its language. The thesis considers this too much to
  ask (§6.2.1, §6.2.2).
- **Trade-off:** modules outside packages have
  [weaker guarantees](dependency-resolution.md#reproducibility). The thesis
  accepts that they are tied to paths on one machine, and that changes to them
  affect the programs that use them (§7.4, §7.5.1). They therefore do not fully
  meet the safety requirement.

### Ask once and remember the choice

If several modules match, KnapSaC asks the developer to choose and stores the
answer as a dependency for later builds (§6.2.3, §10.1.2). Unlike in the thesis,
this always includes what the compiler's fallback finds. Without a previous
choice, KnapSaC fails if it cannot ask. If a new candidate appears later, it asks
again and highlights the previous choice. If it cannot ask then, it uses the
previous choice and shows a warning. See
[Resolving a module name](dependency-resolution.md#resolving-a-module-name).

- **Not chosen:** relying on the compiler to find the right module. This does not
  work for all compilers or in all cases (§3.1.2, footnote 13).
- **Trade-off:** the developer sometimes has to make a choice, and KnapSaC has to
  keep a record of it. If a stored location no longer works, resolution should
  fail and not silently use another module (§7.4.1).

### Store standalone dependencies by source path

Several modules can have the same name, but a source path is unique. KnapSaC
looks up the output location when needed, so it can change without breaking the
dependency (§7.1.2, §7.4.2).

- **Trade-off:** source paths are specific to a machine or user, so these
  dependencies can be reproduced on only one machine (§7.4.2). Each module must
  also have its own source file (§7.3).

### Keep package dependencies within packages

Package modules can depend only on other package modules. Otherwise, changes in
a stray or standalone module could affect a package (§7.1.3, §7.5.2).

- **Trade-off:** all dependencies must be package modules before a module can
  become one. This limits the freedom given to other modules.

### Build packages on Git

A package is closely tied to a Git repository. Tags mark versions, and pushing a
package makes it public (§7.1.3, §7.2.1). Git is so widely used that the thesis
expects this to help adoption (§6.2.3). It also helps to keep publishing simple
for maintainers (§6.3.3). In the thesis, a manifest in the repository brings
dependency information to other machines, like npm's `package.json` (§7.4.3).
KnapSaC instead uses
[a configuration file and a lock file](packages-and-versioning.md#manifest).
Generating the configuration file would overwrite what people add to it.

- **Consequence:** the design needs no package server of its own, but relies on a
  Git remote. Developers cannot yet search for packages that are not installed.
  This is future work (§13.2).

### Versioning

Each dependency on a package module refers to one version. A versioning scheme
is encouraged but not enforced (§7.1.3).

- **Not chosen:** enforcing a scheme. Rules are only worth enforcing if they
  guarantee something. Schemes give the same number different meanings, and
  maintainers can misjudge their changes, so a version cannot guarantee
  compatibility (§5.4, §7.1.3). Following a scheme is still useful, because it
  helps to build trust (§7.1.3).
- **Not chosen:** updating dependencies automatically. Updates need the
  developer's consent (§6.5.3).
- **Trade-off:** dependencies can become outdated. One study in the thesis found
  that fixed versions cause more delay in updates than SemVer ranges (§5.4).
  Update reminders would help (§6.5.3), but the thesis does not design them.
- **Unclear:** the thesis does not directly compare exact versions with ranges.
  Its commands and file format also
  [require SemVer numbers](packages-and-versioning.md#gaps-and-contradictions),
  even though a scheme is not enforced.

### Keep each download in its own directory

Each downloaded package gets a directory with a random name, so several versions
can be installed together. The Nix store inspired this: installing a package
must not change the ones already there (§6.5.2, §8.1).

- **Trade-off:** being able to *install* several versions does not mean a program
  can *use* them together. The language must support that too, and SaC does not
  (§9.4.2).
- **No reason given:** the thesis does not explain why the names are random
  rather than based on the package's contents or dependencies. Random names do
  not let KnapSaC check or recognize contents.

### Keep the registry in one local JSON file

All information is stored in one JSON file on the user's machine (§8.1). The
thesis gives **no reason** for using JSON or a single file, and does not discuss
alternatives.

## Decisions for SaC

### Use KnapSaC alongside `sac2crc`

`sac2crc` entries are only created and maintained correctly in carefully set up
CMake projects, and cannot tell apart modules with the same name (§9.4.1,
ch. 10). KnapSaC adds this information. To keep all existing features,
`sac2crc` stays available as a fallback. The compiler also keeps working without
KnapSaC (ch. 10).

- **Trade-off:** there are still two ways to find modules. A module found by the
  fallback is stored as a stray module, with weaker guarantees.

### Register a file before its type is known

Originally, `add` required the type of item. However, SaC needs information about
dependencies *before* parsing is complete, while it only knows the type
afterwards. Files are now first added as executables and then marked as modules
if necessary (§10.1.1).

- **Trade-off:** this adds a command for one compiler to a generic tool (§13.4).
  It can also rename modules by accident (§13.3.1).

### Link by absolute path

Searching directories by library name can make the linker use the wrong library,
even if KnapSaC finds the right directory. The design therefore passes the full
path (§10.3.2).

- **Not chosen as the final design:** adding KnapSaC's directories to the
  linker's search list (change IV). This was implemented, but the linker can
  still choose the wrong library.
- **Status in the thesis:** linking by absolute path was not implemented. The
  full extent of the problem became clear too late (§10.4).
- **Trade-off:** on macOS, libraries must also be built with an absolute install
  name (§10.3.2).

## Conclusion of the thesis

The thesis concludes that **some degree** of dependency management is possible
without changing a language's syntax, using a fairly simple interface. It calls
KnapSaC a proof of concept, not a complete solution (ch. 12). The thesis is
confident that this also works for other languages, but has tested only SaC
(ch. 12, §13.4). See
[Limitations and future work](limitations-and-future-work.md).
