# What is implemented

This page describes the code in the current checkout. KnapSaC
[starts over](roadmap.md#decision), so step 3I6 removes this code, except for the
test support crate.
[The current code](README.md#what-was-audited) identifies the version that was
audited, explains the method, and covers the refactor branches.

| Status | Meaning |
|---|---|
| **Works** | Normal use was tried with the program and worked. This does not mean that edge cases are correct. |
| **Partial** | Something useful works, but important behaviour is missing or wrong. |
| **Not run** | The command exists, but was not run with the program. |
| **Library only** | Public in the library, but not used by the program. |
| **Missing** | There is no code for it. |

Nothing is an empty stub. `search` is the least finished command: its help has
no description. Two `//TODO` comments in
`src/lib/src/package.rs` mark missing examples in the documentation, not
missing code.

## Structure

| Part | Code | Purpose |
|---|---|---|
| Options and help | `src/tool/src/options.rs`, `Cli` and `Command` | Defines the commands with `clap` |
| Commands | `src/tool/src/main.rs`, `main` | Runs each command, using the library |
| Registry | `src/lib/src/registry.rs`, `Registry` | A JSON file with a list of packages |
| Package | `src/lib/src/package.rs`, `Package` | A local Git repository with an optional remote URL |
| Manifest | `src/lib/src/manifest.rs`, `Manifest` | `manifest.json` in the package root, with modules and dependencies |
| Module | `src/lib/src/module.rs`, `Module` | An identifier and a relative path |
| Dependency | `src/lib/src/dependency.rs`, `Dependency` | A URL only |
| Finding the repository | `src/lib/src/utils.rs`, `infer_working_directory` | Looks in the given path and its parent directories |
| Test support crate | `src/test_support/src/lib.rs`, `TestDir` | Temporary directories and repositories. Only used by tests |

`Manifest` and the functions in `utils.rs` are private to the library.

## Commands

Every command needs a registry path, given with `-r`, `--registry-path` or the
environment variable `KNAPSAC_REGISTRY_PATH`. Except for `initialize`, every
command needs an existing registry file. Saving requires an absolute path that
ends in `.json`.

| Command | What it does | Library functions | Status |
|---|---|---|---|
| `initialize` | Writes an empty registry and replaces any existing file. The help mentions this. | `Registry::initialize` | **Works** |
| `add <PATH>` | Finds the Git repository and registers it, with the URL of the first remote that Git lists. **Also replaces `manifest.json` with an empty manifest.** | `Package::create`, `Registry::add` | **Partial:** [problem 1](problems.md#1-add-and-download-overwrite-manifestjson) and [problem 6](problems.md#6-remote-urls-can-be-lost-or-cause-duplicate-packages) |
| `remove <PATH>` | Removes the package from the registry, but keeps its files. | `Registry::get_by_local_location`, `Registry::remove` | **Partial:** [problem 3](problems.md#3-a-missing-package-or-manifest-stops-other-commands) |
| `download <URL> <DIR>` | Clones a repository into a new directory with a random name, then does the same as `add`. The directory can also be set with `KNAPSAC_PACKAGE_ROOT`. | `Package::download`, `Registry::add` | **Not run.** A documentation test does run `Package::download`, with a local repository. From reading: no version, build or cleanup after errors; also has [problem 1](problems.md#1-add-and-download-overwrite-manifestjson). |
| `add-dependency -v <URL> <PATH>` | Adds a URL to the package's manifest. It does not check or download the dependency. | `Package::add_dependency` | **Works** |
| `remove-dependency -v <URL> <PATH>` | Removes a URL from the package's manifest. | `Package::remove_dependency` | **Works** |
| `add-module <FILE> [-i <ID>]` | Adds a file to the manifest of the package that contains it. The default identifier is the file name without its extension. | `Package::strip_prefix`, `Module::create`, `Package::add_module` | **Partial:** [problem 4](problems.md#4-some-paths-crash-add-module-and-remove-module) and [problem 5](problems.md#5-one-file-can-have-several-module-entries) |
| `remove-module <FILE>` | Removes one module entry for the file. | `Package::get_module_by_location`, `Package::remove_module` | **Partial:** the same two problems |
| `search [ID]...` | Prints the packages that have **at least one** of the identifiers. Without identifiers, it finds nothing. | `Registry::search_by_module_identifiers` | **Partial:** see [Search](#search) |

In these commands, `<PATH>` can be anywhere in the package's repository. The
commands for dependencies and modules need a registered package.

### Tested commands

Every command except `download` was run with a temporary registry and a small
package. **These runs used a build from before `202023c`** and were not
repeated. [Method and checks](README.md#method-and-checks) explains why the
results are still expected to apply. The package had one source file, `a.sac`,
and an HTTPS remote. These were the results:

- After `initialize` and `add`, both JSON files had the expected structure.
- `add-module` used `a` as the default identifier, and `-i my_a` set a different
  one.
- Adding and then removing a dependency changed the manifest as expected, both
  times.
- `remove-module` removed an entry, but not every entry for the file.
- `remove` removed the package from the registry. Running it again printed "No
  package found" but **exited with code 0**.
- Running `add` again **erased** the module and the dependency.
- `add` **replaced a file called `manifest.json` that contained something else**.
  The command then failed because the registry's name ended in `.txt`, but the
  file had already been replaced.
- `search a missing` found a package that only had a module called `a`.

### Search

`search` was run with one matching identifier and one that did not exist. It
prints packages, but does not say which module matched or give the module's path.
The package's local path is also
[printed as its remote location](problems.md#7-search-shows-the-wrong-remote-location).
Packages are printed in no fixed order.

## Features in the design

| Design feature | Status | Current behaviour |
|---|---|---|
| [Registry format](../design/registry-format.md) | **Partial** | A JSON file can be saved and loaded, but has a different structure: a list of packages under `packages`, and no `items`. The path can be configured. |
| [Standalone modules](../design/concepts-and-terminology.md#standalone-modules) | **Missing** | Modules exist only inside packages. |
| [Executables](../design/concepts-and-terminology.md#executables) | **Missing** | |
| [Stray modules](../design/concepts-and-terminology.md#stray-modules) | **Missing** | |
| [Package modules](../design/concepts-and-terminology.md#package-modules) | **Partial** | Have an identifier and a relative path, but no output location or dependencies. |
| [Dependencies](../design/dependency-resolution.md) | **Partial** | A package has a set of URLs. The design instead stores the dependencies of each module or executable. |
| Resolving dependencies and remembering choices | **Missing** | |
| [Package identity](../design/packages-and-versioning.md#identity) | **Partial** | Uses the local path and an optional URL. There is no package identifier. |
| [Versions and publishing](../design/packages-and-versioning.md#versions) | **Missing** | |
| [Building modules](../design/packages-and-versioning.md#building-modules) | **Missing** | No compiler settings are stored, and no compiler is called. |
| [Configuration file and lock file](../design/packages-and-versioning.md#manifest) | **Missing** | The old `manifest.json` stores modules and dependency URLs. It has no package identifier, version or `language`, and an existing manifest is never imported. |
| [Create](../design/packages-and-versioning.md#create) | **Missing** | `add` registers a repository. It does not turn modules into a package, create a Git repository, or check that the package has modules. |
| [Upload](../design/packages-and-versioning.md#upload) | **Missing** | |
| [Download](../design/packages-and-versioning.md#download) | **Partial** | Clones the default branch and registers the package. It cannot select a version or build. |
| [Compiler integration](../design/compiler-integration.md) | **Missing** | There are no commands to register a source file, mark a module, get an output location, or use `has`. `sac2c` is not in this repository. |

### Commands in the design

| Designed command | In the program |
|---|---|
| [`add <SOURCE_FILE> <OUTPUT_DIRECTORY>`](../design/command-line-interface.md#add) | **Different:** `add` registers a Git repository and takes one path |
| [`mark-as-module`](../design/command-line-interface.md#mark-as-module) | **Missing** |
| [`remove <SOURCE_FILE>`](../design/command-line-interface.md#remove) | **Different:** `remove` removes a package |
| [`get`](../design/command-line-interface.md#get) | **Missing** |
| [`has by-id`](../design/command-line-interface.md#has-by-id) and [`has by-source`](../design/command-line-interface.md#has-by-source) | **Missing** |
| [`search`](../design/command-line-interface.md#search) | **Different:** it prints packages, and has no path type or choice |
| [`package create`, `publish` and `upload`](../design/command-line-interface.md#package-commands) | **Missing** |
| [`package download`](../design/command-line-interface.md#package-download) | **Different:** `download <URL> <DIR>` takes no version |
| [`dependencies … add`, `get` and `has`](../design/command-line-interface.md#dependency-commands) | **Missing.** `add-dependency` adds a URL to a package, which is something else. |

`initialize`, `add-module` and `remove-module` are not in the design.
`remove-dependency` performs an operation on package URLs. The design has no
command for [removing dependencies](../design/command-line-interface.md#operations-without-a-command).

## Library functions the program does not use

These are **library only**. They are used in documentation examples:

- `Registry::contains`, `Registry::count_packages` and `Registry::is_empty`
- `Package::has_dependency` and `Package::has_module`

## Test coverage

There are 21 unit tests and 17 documentation tests. **The user ran them on Linux
for step 2I1, and all of them passed:** the unit tests, the documentation tests,
each unit test on its own, and `cargo test --workspace` twice in a row. After
2I5, the AI ran `cargo test --workspace` and the two changed tests on their own.
They passed too.

| Code | Tests | What they cover |
|---|---|---|
| The program | None | Command parsing, output, exit codes and complete commands are not tested. |
| `Registry` | 10 unit tests and 8 documentation tests | Saving, creating, loading, adding, removing and finding packages, and their errors |
| `Package` | 5 unit tests and 7 documentation tests | Creating, downloading from a local repository, paths, dependencies and modules, and their errors |
| `Module` | 1 unit test and 2 documentation tests | Identifiers, and rejecting absolute paths |
| `Manifest`, `Dependency` and `utils.rs` | No tests of their own | Used indirectly by other tests |
| The test support crate | 5 unit tests | New directories and their removal, rejected names, finding a parent repository, and Git settings that make a clone unsafe |

These important cases have no test:

- keeping an existing manifest when adding or downloading a package;
- searching, including when a package or manifest is missing;
- SSH remotes, and adding a package again after its remote changes;
- several entries for the same module file;
- relative paths given to the commands;
- failed or interrupted writes.

## Help text

The program's only help is its built-in `--help`, which comes from
`src/tool/src/options.rs`. From reading the code, every command except `search`
has a description.
