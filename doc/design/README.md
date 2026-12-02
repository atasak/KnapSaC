# Design overview

> **This design is being replaced.** KnapSaC becomes a package manager for SaC
> only, which works like Cargo does for Rust.
> [Phase 10](../dev/plan/phase-10.md) records the decisions so far and rewrites
> these pages. Until then, they describe the previous design, and the decisions
> in phase 10 take precedence where the two differ.

This section is the **source of truth** for the design of KnapSaC. It started
from Job Cuppen's master's thesis, *Language-Agnostic Dependency Management*
(version of 6 June 2023), which is now background. You do not need to have read
it.

> These pages describe **the design in the thesis**, unless they say that
> KnapSaC does something differently. When a gap is settled, the page is updated
> with the new design and how it differs from the thesis. The commands and JSON
> formats in the thesis are only a starting point. They can change where that is
> clearly better, because nothing has to stay compatible with them.
>
> **The code may differ from the design.** The thesis itself says that its
> implementation deviates slightly from its descriptions (§10.4). Remarks such
> as "not implemented" come from the thesis and describe the situation in 2023.
> For the current state, see [The current code](../dev/README.md).

## The design in brief

KnapSaC keeps track of which modules a program depends on and where their build
artifacts are. Compilers ask KnapSaC for this information, so a language can use
it without changing its syntax or parser.

```text
   developer / maintainer              compiler (such as sac2c)
       |            ^                      |            ^
       | commands   | choices to make      | commands   | paths, yes/no
       v            |                      v            |
   +------------------------------------------------------------+
   |  KnapSaC       command-line tool                           |
   |  KnapSaC-lib   Rust library that implements the commands   |
   +------------------------------------------------------------+
       |                     |                       |
       v                     v                       v
   registry             package directories     remote Git
   (one JSON file)      (local Git repos)       repositories
```

This diagram combines §7.2, §8.1, ch. 10 and Appendix B. It is not a figure from
the thesis.

The main ideas are:

- **Dependencies do not have to be packages.** There are
  [three kinds of module](concepts-and-terminology.md#kinds-of-module). *Stray*
  modules are known only by name and output location. *Standalone* modules are
  tracked by source path. *Package* modules belong to a package with a version.
  An *executable* can have dependencies, but cannot be one.
- **KnapSaC never guesses, and remembers choices.** If a name could refer to
  several modules, including one found by the compiler's fallback, the developer
  chooses one. If KnapSaC cannot ask, it fails. It
  [stores the choice](dependency-resolution.md#resolving-a-module-name) for later
  builds. If a new candidate appears, it asks again and highlights that choice.
  If it cannot ask then, it uses that choice and shows a warning.
- **Languages are plugins.** The core does not depend on any language. A
  [backend](compiler-integration.md#backends) handles the compiler interface for
  one language.
- **Configuration is separate from generated information.** People write a
  [configuration file](packages-and-versioning.md#manifest), and only if the
  project needs one. KnapSaC writes a lock file with the exact package
  dependencies, and keeps the local registry.
- **Guarantees depend on the kind of module.** Package modules may depend only on
  other package modules. They are the only kind meant to be reproducible on
  other machines: the same source code, but not always the same binaries. Their
  design still has
  [important gaps](packages-and-versioning.md#gaps-and-contradictions).
- **Packages use Git.** Versions are Git tags, and packages are shared through
  remote Git repositories.
- **The linker must use the chosen libraries.** This requires
  [linking by absolute path](sac-compiler-integration.md#change-v-link-by-absolute-path),
  which the thesis designs but did not implement.

## Pages

| Page | Contents |
|---|---|
| [Design rationale](rationale.md) | Goals, requirements, decisions, alternatives and trade-offs |
| [Concepts and terminology](concepts-and-terminology.md) | Terms, kinds of module, and packages |
| [Registry format](registry-format.md) | The JSON file, its fields, and rules for consistency |
| [Packages and versioning](packages-and-versioning.md) | Identity, storage, versions, the manifest, builds, and the life of a package |
| [Dependency resolution](dependency-resolution.md) | Allowed dependencies, finding modules, reproducibility and safety |
| [Command-line interface](command-line-interface.md) | All commands, and operations without a command |
| [Compiler integration](compiler-integration.md) | What any compiler needs to do to use KnapSaC |
| [SaC compiler integration](sac-compiler-integration.md) | The five changes to `sac2c` |
| [Limitations and future work](limitations-and-future-work.md) | Limitations and ideas named in the thesis |

Start with the rationale and concepts. Before implementing something, also read
**Gaps and contradictions** on the relevant page. These sections list decisions
that the thesis leaves open.

## References and labels

- "§8.1", "ch. 10" and "B.12" refer to a section, chapter and appendix section
  of the thesis. Figure and footnote numbers are also those of the thesis.
- Page numbers are the printed ones. For numbered pages, add 7 to get the page in
  the PDF: printed page 40 is PDF page 47.
- Anything marked as inferred, implied, suggested or a consequence is an
  interpretation, not a statement from the thesis. The same applies to
  suggestions and consequences under "Gaps and contradictions".
- The examples come from the thesis, sometimes combined or shortened. The text
  says when examples are combined.
- Chapter 10 is titled "Contribution VI", but it is the *fourth* contribution
  (§1.4, ch. 9). "VI" is probably a mistake for "IV".

## Parts of the thesis used

| Part of the thesis | Use in this section |
|---|---|
| Ch. 1 and 3: introduction and problems | Only the goals and problems, in the rationale |
| Ch. 2: terminology | Concepts and terminology |
| Ch. 4: npm and Nix | Not covered; lessons come from later chapters |
| Ch. 5: versioning schemes | Only the conclusions that affect the design |
| Ch. 6: common features | Only the requirements and lessons behind them |
| Ch. 7, 8 and 10, and Appendices A and B: design and implementation | Covered |
| Ch. 9: SaC | Only what is needed for the compiler changes |
| Ch. 11: related work | Only ideas that affect the design or future work |
| Ch. 12 and 13: conclusion and future work | Covered, except for the code size figures in ch. 12 |
