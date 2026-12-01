# Command-line interface

This page describes the commands in Appendix B of the thesis (pp. 67–82). People,
compilers and possibly other tools can use them. The `KnapSaC` program provides
the commands, and the `KnapSaC-lib` library implements them (ch. 10, p. 50).

The thesis calls commands by names such as `knapsac-has-by-id`. On the command
line, the words are separate: `knapsac has by-id`.

The thesis says that its implementation deviates slightly from Appendix B
(§10.4). **This page describes the design, not the current program.** The
implementation remarks on this page come from the thesis and date from 2023.

**These commands are only a starting point.** Phase 4 can change them where that
is clearly better, and describes each difference.

**Not described here yet:** the command for the single
[`resolve` operation](dependency-resolution.md#resolving-a-module-name), which
compilers will use instead of several separate commands. Phase 4 decides its
exact interface.

## Conventions

- Appendix B assumes that all paths point to valid, existing files, directories
  or Git repositories. The examples use absolute paths.
- The `has` commands give their answer as an exit code: 0 for yes and non-zero
  for no. The B.7 example uses 1 for no.
- Other exit codes, error messages and the exact output format are not specified,
  except for the list printed by [`search`](#search).

## Overview

| Command | Purpose | Thesis |
|---|---|---|
| `add` | Register an item | B.2 |
| `mark-as-module` | Turn an executable into a standalone module | B.3 |
| `remove` | Remove an item from the registry | B.4 |
| `get` | Get an output location | B.5 |
| `has by-id` | Check whether a module identifier exists | B.6 |
| `has by-source` | Check whether a source path exists | B.7 |
| `search` | Find modules by identifier | B.8 |
| `package create` | Turn standalone modules into a package | B.9 |
| `package publish` | Create a new version | B.10 |
| `package upload` | Push a package to a remote repository | B.11 |
| `package download` | Install one version of a package | B.12 |
| `dependencies … add stray-module` | Add a stray dependency | B.13 |
| `dependencies … add standalone-module` | Add a standalone dependency | B.14 |
| `dependencies … add package-module` | Add a package dependency (**not implemented, according to the thesis**) | B.15 |
| `dependencies … get` | Get a dependency's output location | B.16 |
| `dependencies … has` | Check whether a dependency exists | B.17 |

## Item commands

### `add`

```text
knapsac add <SOURCE_FILE> <OUTPUT_DIRECTORY>
```

Adds an item without an identifier, so it counts as an executable until
`mark-as-module` is used (B.2). It only records information about an existing
file and creates no project files (§7.2.1).

This is the final design. The original command also took an `<ITEM_TYPE>` of
`module` or `executable` (B.1). That argument was dropped because the SaC
compiler has to register a file
[before it knows its type](sac-compiler-integration.md#change-i-register-the-file)
(§10.1.1).

### `mark-as-module`

```text
knapsac mark-as-module <SOURCE_FILE> <IDENTIFIER>
```

Sets the item's identifier, which turns an executable into a standalone module
(B.3).

**Known problem:** for an existing module, the command replaces the identifier
but does not update dependencies on that module. The thesis calls this renaming
unintended (footnote 40, §13.3.1). The command exists only because of how the SaC
compiler works (§13.4).

### `remove`

```text
knapsac remove <SOURCE_FILE>
```

Removes an executable or standalone module from the registry, along with all
dependencies on it (B.4, §13.3.2). It deletes nothing else from disk (§7.2.1).
Packages and package modules are not supported (footnote 41, §13.3.2).

### `get`

```text
knapsac get <SOURCE_FILE>
```

Returns the output location that belongs to an absolute source path. It should
work for executables, standalone modules and package modules (B.5,
footnote 42).

### `has by-id`

```text
knapsac has by-id <IDENTIFIER>
```

Checks whether at least one module has the given identifier (B.6).

### `has by-source`

```text
knapsac has by-source [-i <ITEM_TYPE>] <SOURCE_FILE>
```

Checks whether the given source path is registered. `-i module` or
`-i executable` limits the check to that type (B.7). Appendix B writes the
usage as `[OPTIONS]` and lists `-i` separately.

## Search

```text
knapsac search <PATH_TYPE> <IDENTIFIER> [CHOICE]
```

Finds modules with the given identifier (B.8). `<PATH_TYPE>` is `source` or
`output` and determines which path is returned. If there are several candidates,
the command prints a numbered list. Running it again with a `<CHOICE>` returns
the path of that candidate.

For example, in the B.8 registry, `knapsac search source module_a 3` selects a
package module and returns
`/path/to/knapsac_root/sdEd23/module_a/a.src`.

[Dependency resolution](dependency-resolution.md#searching-and-choosing) shows the
list, and explains the case with one candidate and choice 0.

## Package commands

[Packages and versioning](packages-and-versioning.md#operations) describes what
each of these commands does.

### `package create`

```text
knapsac package create <IDENTIFIER> <PACKAGE_ROOT> <COMPILER_COMMAND_NAME> <OUTPUT_OPTION>
```

If the output option itself starts with a hyphen, put `--` before it. Otherwise
KnapSaC treats it as one of its own options (footnote 43). With the subcommand
from the usage text, the B.9 example becomes:

```text
knapsac package create example_pkg_x /path/to/x comp -- --out
```

### `package publish`

```text
knapsac package publish <IDENTIFIER> <VERSION_INCREMENT>
```

`<VERSION_INCREMENT>` is `major`, `minor` or `patch`.

### `package upload`

```text
knapsac package upload [OPTIONS] <IDENTIFIER>
```

| Option | Meaning |
|---|---|
| `-g <GIT_URL>` | Remote Git repository; the identifier is changed to match it |
| `-f`, `--force` | Do a forced push |

### `package download`

```text
knapsac package download <REMOTE_LOCATION> <VERSION>
```

## Dependency commands

`<SOURCE_FILE>` is the source path of the item that *has* the dependency. The
stored entries are described in
[Registry format](registry-format.md#dependency-entries).

### `add stray-module`

```text
knapsac dependencies <SOURCE_FILE> add stray-module <DEP_ID> <DEP_OUT_PATH>
```

Stores the identifier and the output location in a `Stray` entry (B.13).

### `add standalone-module`

```text
knapsac dependencies <SOURCE_FILE> add standalone-module <DEP_SOURCE_PATH>
```

Stores the source path in a `Standalone` entry. In the example, the key is the
target module's identifier. The command must refuse to add a dependency on an
executable (B.14).

### `add package-module`

```text
knapsac dependencies <SOURCE_FILE> add package-module <PKG_ID> <VERSION> <MOD_ID>
```

Should work like the other two commands, but was not implemented (B.15). Note
the order: the command takes the version *before* the module identifier, while
the stored array has it *last* (Fig. 51).

### `get`

```text
knapsac dependencies <SOURCE_FILE> get <DEPENDENCY_IDENTIFIER>
```

Returns the dependency's output location (B.16). The thesis gives an example only
for a standalone dependency. See
[Finding the output location](dependency-resolution.md#finding-the-output-location)
for the other kinds.

### `has`

```text
knapsac dependencies <SOURCE_FILE> has <DEPENDENCY_IDENTIFIER>
```

Performs the same lookup as `get`, but answers with an exit code (B.17).

## Operations without a command

§7.2.1 lists these operations, but Appendix B has no command for them:

| Operation in the concept | Thesis remarks |
|---|---|
| Remove a dependency | Implemented and used by `remove`, but not available as a command (§10.4) |
| Remove a package or package module | `remove` does not support it (footnote 41, §13.3.2) |
| Get information about an installed package by its identifier | None. `get` takes a source path and returns only an output location. |
| Check for a package module by package identifier and relative path | None. `has by-source` takes one absolute path. |
| Register a package module separately | None. Package modules are added only through `package create` and `package download`. |

## Gaps and contradictions

- **Different spellings.** Use the usage text where it differs from the examples:

  | Command | Usage text | Elsewhere |
  |---|---|---|
  | Create a package (B.9) | `knapsac package create` | Example: `knapsac create` |
  | Add a standalone dependency (B.14) | `add standalone-module` | Example: `add-standalone` |
  | Its argument (B.14) | `<DEP_SOURCE_PATH>` | Argument list: `<DEP_SOURCE_FILE>` |
  | Dependency commands | `dependencies` | §13.3.3: `knapsac-dependency-add/get/has` |

- **Letter case.** B.13 uses `Math` in the command and the registry, but `math` in
  the text. The thesis does not say whether identifiers are case-sensitive.
- **`has by-source`.** The B.7 text says that it looks for a *module*, but `-i`
  also accepts executables. It does not say whether package modules are included.
- **`has by-id`.** The thesis does not say whether this includes package modules.
  `search` does include them.
- **Repeated or invalid calls.** The thesis does not say what happens when an item
  or dependency is added twice, or when an item, dependency or search choice does
  not exist. `has` is the exception: it returns a non-zero code if it finds
  nothing.
- **Undoing `mark-as-module`.** There is no command to turn a module back into an
  executable. The thesis does not say what should happen if a source file changes
  from one to the other.
- **Dependencies of package modules.** The thesis does not say whether the
  `dependencies` commands accept a package module's path as `<SOURCE_FILE>`.
