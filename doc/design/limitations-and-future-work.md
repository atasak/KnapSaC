# Limitations and future work

This page lists limitations and future work **named in the thesis**. The
implementation remarks date from June 2023. For the current state, see
[The current code](../dev/README.md).

Details that are missing from the thesis, or on which it contradicts itself, are
under "Gaps and contradictions" on each design page.

## Accepted limitations of the design

| Limitation | Thesis |
|---|---|
| Compilers must change how they handle modules and linking. | §6.1.3, §7.3 |
| Dependencies on standalone modules can be reproduced on one machine only. | §7.4.2 |
| Changes to stray or standalone modules affect the programs that use them, at the latest when those are recompiled. | §7.5.1 |
| If a different module is moved to the recorded location of a stray module, KnapSaC uses it. | footnote 29 |
| Versioning rules are not enforced, so version numbers do not guarantee compatibility. | §5.4, §7.1.3 |
| Package modules can depend only on package modules. | §7.1.3 |
| Users probably still need to run the package commands themselves. | §7.2, §10.4 |

## Implementation limitations

| Limitation | Thesis |
|---|---|
| Linking by absolute path is not implemented, so the linker can still use the wrong library. | §10.4, §13.1 |
| `dependencies … add package-module` is not implemented. | B.15 |
| Depending on package modules is untested. In theory, only a few package-specific calls are missing. | §13.3.3 |
| `remove` does not support packages or package modules. | footnote 41, §13.3.2 |
| Dependencies can be removed internally, but there is no command for it. | §10.4 |
| `mark-as-module` can rename a module without updating the dependencies on it. | footnote 40, §13.3.1 |
| `package upload` does not update the package identifier correctly. | footnote 44 |
| `search` finds only installed packages. | §13.2 |
| The commands, their code and the registry format deviate slightly from the descriptions. The thesis lists only some of the differences. | §10.4 |
| KnapSaC has been applied only to SaC and may contain SaC-specific details, such as `mark-as-module`. | §13.4 |

The thesis says the commands to create, version, upload and download packages are
implemented (§10.4). That does not include *depending* on package modules, which
is untested (§13.3.3).

## Future work

- **Link by absolute path** (§13.1). See
  [change V](sac-compiler-integration.md#change-v-link-by-absolute-path).
- **Offer online packages in search results** (§13.2) and install a package when
  the developer chooses it. Developers would no longer need to stop the build,
  run `package download` and start again.
- **Improve the commands** (§13.3). Fix renaming with `mark-as-module`, support
  packages in `remove`, and finish and test package dependencies.
- **Use KnapSaC with other compilers** (§13.4) to find SaC-specific assumptions.
  It might also work as a system package manager, but the design would probably
  need to be reconsidered.
- **Study other package managers** (§13.5). Go's is mentioned because it uses
  Git, enforces SemVer, and identifies packages by the user and repository in
  their Git URL.
- **Standardize package management** (§13.6), with a common interface for
  languages and compilers.

The thesis mentions two other ideas outside the future work chapter:

- **Check versioning rules automatically.** Related work shows that this is
  possible, which might allow stricter rules (§11.0.1, ch. 12).
- **Use constraint solvers** to choose between versions (§11.1.2).

The thesis also says that a way to remind developers about updates, or tell them
about new versions, can keep dependencies from becoming outdated (§6.5.3). It
neither designs this nor lists it as future work.

## Long-term direction

This goes further than the thesis. KnapSaC should eventually work more like Cargo
does for Rust. **Dependency resolution comes first**, and none of the following
is designed yet:

- KnapSaC can read an online **package index**. This is not the same as
  [the registry](concepts-and-terminology.md#knapsac-terms), which is a local
  file. The index lists packages and the locations of their Git repositories. It
  does not store versions, because KnapSaC can get them from the Git tags. The
  code stays in Git, and downloading directly from a Git URL keeps working. To
  make an index possible later, a package's identity must be separate from the
  location it is downloaded from.
- An **update command** checks the Git repositories that KnapSaC knows about for
  new tags. From each version's configuration file, it builds an index from each
  module to the packages that contain it. KnapSaC saves the results, and shows
  when it last checked. This command is added together with the package index,
  after the package operations.
    - KnapSaC reminds the user from time to time to run the command, or a setting
      makes it run automatically from time to time. Both are possible.
      [`resolve`](dependency-resolution.md#resolving-a-module-name) never runs it.
    - KnapSaC can tell the user about newer versions, possibly with a setting or
      a command. These only become candidates when they are installed.
- It has build and run commands, which call the SaC compiler.
- These commands can automatically download everything that is needed. They only
  use exact versions that were already chosen, and never choose or update a
  version without the developer's consent.
- The [configuration file](packages-and-versioning.md#manifest) also describes
  the executables, build modes and compiler flags. There can be several of each.

There are also two ideas for dependency resolution:

- **History of choices.** KnapSaC records when each choice was made, so that
  developers can look back at earlier choices. Choices made before this exists
  will not be in the history.
- **Aliases**, if the design of SaC supports them. A developer can give a package
  an alias, so that two packages, or two versions of one, can be used together in
  the same project.
