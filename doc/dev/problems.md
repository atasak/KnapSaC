# Known problems

This page has four separate parts:

1. [Confirmed defects](#confirmed-defects) in the current code, most serious
   first.
2. [Differences from the design](#differences-from-the-design). The code works
   differently or lacks a feature, but this is not necessarily a bug.
3. [Uncertain concerns](#uncertain-concerns), which need a decision or more
   research.
4. [Problems in `module_deps_refactor_2`](#problems-in-module_deps_refactor_2).
   These do **not** affect the current code.

**Reproduced** and **found by reading** are explained under
[Method and checks](README.md#method-and-checks). Commands that reproduced
problems 1, 5, 7 and 8 were run with a build from before `202023c`. They were not
repeated. Questions the thesis leaves open are listed on the design pages, not
here.

## Confirmed defects

### 1. `add` and `download` overwrite `manifest.json`

**Severity:** critical (data loss). **Verified:** reproduced with `add`; found
by reading for `download`.

- **Location:** `Package::create` in `src/lib/src/package.rs`, called by
  `add` in `src/tool/src/main.rs` and by `Package::download`. The file is
  written by `Manifest::save` in `src/lib/src/manifest.rs`.
- **Trigger:** running `add` on a repository that already has a `manifest.json`,
  including a package that is already registered. `download` does the same to
  the manifest it has just cloned.
- **Consequence:** the file is replaced with an empty manifest, without a
  warning. KnapSaC's modules and dependencies are lost. A `manifest.json` that
  belongs to another tool is lost too. Git can restore the last committed
  version, but not uncommitted changes or an untracked file.

Three details make this worse:

- The manifest is replaced **before** the registry is saved. In the test, saving
  failed because the registry file was called `registry.txt`. The registry did
  not change, but the manifest had already been replaced. A relative registry
  path would have the same effect (found by reading).
- `add` uses the nearest repository in the path or its parents. If the intended
  directory is not a repository but is inside one, the **parent repository's**
  file is replaced (found by reading).
- Downloading a package loses its module and dependency information in the
  downloaded copy. The manifest therefore cannot transfer this information to
  another machine.

### 2. The tests affect files outside the project

**Severity:** high (data loss and unreliable tests). **Verified:** found by
reading. No tests were run.

This applies to both the **unit tests** and the **documentation tests**. Do not
run them normally until they are safe.

- **Location:** the unit tests in `src/lib/src/registry.rs`, and
  documentation tests in `registry.rs` and `package.rs` in the same directory.
- **Trigger:** running `cargo test --workspace`. At the root, plain `cargo test`
  also runs them.
- **Consequences:**
  - Tests use fixed names in `env::temp_dir()`, such as `registry.json`,
    `registry.txt`, `invalid.json`, `invalid.txt` and `mock_package_known`. They
    can replace other files with those names. `test_save` deletes
    `registry.json`, and one documentation test deletes the directory
    `not_a_repository` and everything in it.
  - `test_save` **requires** `registry.json` to exist. It fails if the file is
    missing, for example when run by itself with an empty temporary directory.
  - Tests share files and can run at the same time, so they can interfere with
    each other. The result can depend on their order or on an earlier run.
  - Three documentation tests clone `https://github.com/jcuppen/JSON`: the first
    examples for `Package::download` and `Package::add_module`, and the example
    for `Package::remove_module`. They depend on the network and on an external
    repository that can change. Each leaves a clone in the temporary directory.
  - Some `should_panic` examples also accept a panic during setup. For example,
    the one that loads `registry.txt` passes if the file is missing, because its
    `assert!` panics before `Registry::load` is called.

### 3. A missing package or manifest stops other commands

**Severity:** high. **Verified:** found by reading. The test was
[blocked](README.md#method-and-checks).

- **Location:** `Manifest::load` in `src/lib/src/manifest.rs`,
  `Registry::search_by_module_identifiers` in
  `src/lib/src/registry.rs`, and `discover_git_repository` in
  `src/lib/src/utils.rs`.
- **Trigger:** a registered package has been moved or deleted, or its manifest is
  missing or invalid.
- **Consequence:** `search` crashes as soon as it reaches that package. One
  broken package can therefore **prevent all searches**. The program prints
  results only after checking every package, so it prints none of them.
  - **The package cannot always be removed.** `remove` needs to find the Git
    repository. If the package's directory is gone and no parent directory is a
    repository, the command crashes. The registry then has to be edited by hand.
    If there is a repository in a parent directory, the command looks for that
    one instead.
  - If only the manifest is missing, `remove` still works. The commands for that
    package's modules and dependencies crash.

### 4. Some paths crash `add-module` and `remove-module`

**Severity:** medium. **Verified:** found by reading. The test was
[blocked](README.md#method-and-checks).

- **Location:** `Package::strip_prefix` in `src/lib/src/package.rs`,
  called from `src/tool/src/main.rs`.
- **Trigger:** giving a relative path, such as `add-module src/a.sac`, or an
  absolute path that does not start with the registered package root, such as
  one that reaches the root through `..`.
- **Consequence:** the repository can be found, but removing its root from the
  start of the path fails and the program crashes. The help says that **relative
  paths are allowed**.
- **Related:** the paths are not normalized. With an absolute path such as
  `<package>/../<package name>/a.sac`, the prefix matches. `add-module` then
  stores `../<package name>/a.sac` instead of `a.sac`. This path stops working
  when the package's directory is renamed. It also counts as a different module
  from `a.sac`.

### 5. One file can have several module entries

**Severity:** medium. **Verified:** reproduced.

- **Location:** `Module` (the derived `Eq` and `Hash`) in
  `src/lib/src/module.rs`, and `Manifest::add_module` and
  `Manifest::get_module_by_location` in `src/lib/src/manifest.rs`.
- **Trigger:** adding the same file with two identifiers.
- **Consequence:** both entries are stored, because the comparison uses both the
  identifier and the path. `remove-module` then removes one of them. Which one
  depends on the order of a hash set. In the test, one entry remained.
- **Related, found by reading:** several files in the same package can have the
  same identifier. The design requires identifiers to be
  [unique within a package](../design/concepts-and-terminology.md#package-modules).

### 6. Remote URLs can be lost or cause duplicate packages

**Severity:** medium. **Verified:** found by reading.

- **Location:** `Package::create` and `Package` (the derived `Eq` and `Hash`) in
  `src/lib/src/package.rs`, and `Registry::add` in
  `src/lib/src/registry.rs`.
- **SSH-style remotes:** Git allows `git@host:user/repo.git`, but this is not a
  valid URL for `Url::parse`. The error is ignored, and `add` stores `null` as
  if there were no remote. The help for `add` does not mention this limit. The
  help for `download` and for dependencies does say that SSH is not supported.
- **Changed remotes:** a package's identity includes its remote. If `add` is run
  again after the remote changes, a **second entry for the same directory** is
  added. Lookups and `remove` use only the path, so they find one of the two
  entries. `remove` leaves the other.
- **Several remotes:** the first one that Git lists is used, not specifically
  `origin`.

### 7. `search` shows the wrong remote location

**Severity:** medium. **Verified:** reproduced.

- **Location:** `Display for Package` in `src/lib/src/package.rs`.
- **Trigger:** any search with a result.
- **Consequence:** `remote location` shows the **local** path, because the code
  prints `local_location` twice. The URL is never shown.

### 8. Failures are hard to handle

**Severity:** medium. **Verified:** partly reproduced; see below.

- **Location:** `src/tool/src/main.rs`, and calls to `unwrap`, `expect` and
  `panic!` throughout the library.
- **Exit code 0 after a failure (reproduced with `remove`):** when a package is
  not found, the program prints a message to standard output and exits with
  code 0. The commands for modules and dependencies, and an unknown module in
  `remove-module`, do the same (found by reading). Scripts cannot detect this
  with the exit code.
- **Crashes (reproduced with an invalid registry name):** expected errors cause a
  Rust panic with exit code 101. The library's public functions do not return
  errors that its users can handle.
- **Lost details (found by reading):**
  - `Registry::load` reports *every* read error as "No registry found",
    including missing permissions. `Manifest::load` does the same with
    "No manifest found".
  - `Package::download` hides the cause of a failed clone. It also leaves behind
    the directory that it created.

### 9. `generate_man.sh` can produce incorrect help

**Severity:** low. **Verified:** found by reading the script and `man.txt`.

- **Location:** `generate_man.sh` and `man.txt`.
- **Wrong directory or missing program:** the script uses relative paths, does
  not build the program, and does not stop after errors. It replaces `man.txt`
  at the start. If it runs in the wrong directory, it writes a `man.txt` there.
  If it runs in the root before the program is built, the help in the existing
  file is lost.
- **Portability:** the script uses `#!/bin/sh` with `echo -e`. Not every `sh`
  supports this option, and some print `-e` as text.
- **Local settings in the help:** `clap` includes the values of environment
  variables in the help text. `man.txt` contains
  `KNAPSAC_REGISTRY_PATH=/home/job/registry.json`, a path from someone's
  computer.
- **Missing section:** the script does not run `search --help`.

### 10. Dependency versions are not locked

**Severity:** low. **Verified:** Git's ignore rules were checked with
`git check-ignore`. The effect on later builds was found by reading.

- **Location:** `.gitignore` and the `Cargo.toml` files.
- **Trigger:** building from a fresh checkout.
- **Consequence:** `Cargo.lock` is ignored by Git. Cargo can therefore choose
  different compatible versions over time, and a later build can behave
  differently or fail. The current versions do compile. This matters because the
  repository contains a program, not only a library.

## Differences from the design

The [comparison of features](implemented.md#features-in-the-design) lists
everything. These differences have the greatest effect:

| Topic | Current code | Design |
|---|---|---|
| Main purpose | Lists Git packages, their files and their dependency URLs | [Finds the build artifacts](../design/dependency-resolution.md) that a compiler needs |
| Registry | `packages` is a list; there is no `items` | [`packages` and `items` are maps](../design/registry-format.md#top-level), with paths as keys |
| Where modules are stored | In the manifest, which every search reads | In the [registry](../design/registry-format.md#packages). The manifest transfers package information to other machines. |
| Dependencies | URLs that belong to a package | [Three kinds](../design/registry-format.md#dependency-entries), which belong to a module or executable |
| `add` and `remove` | Work on Git packages | Work on [modules and executables](../design/command-line-interface.md#item-commands) |
| Packages | No identifier, version or build information | All three, with Git tags as [versions](../design/packages-and-versioning.md#versions) |
| Empty packages | Allowed | [Not allowed](../design/concepts-and-terminology.md#packages) |
| Search | Prints packages with any of the identifiers | Returns the path of [one chosen module](../design/dependency-resolution.md#searching-and-choosing) |
| Compiler interface | None | [Commands with paths and exit codes](../design/command-line-interface.md) |

**The registry formats are incompatible.** Changing the types in the code is not
enough. Existing registries and manifests must be converted, or their users must
be told to start again. That is a [decision for the project](roadmap.md#decisions).

## Uncertain concerns

These were found by reading. Their practical effect was not tested.

- **Interrupted or simultaneous changes.** `Registry::save` and `Manifest::save`
  write directly to the file, without locks or a temporary file. An interrupted
  write could damage it. If two processes make changes at the same time, one
  change could be lost. The design
  [does not cover this](../design/registry-format.md#gaps-and-contradictions),
  but it matters if several compilers run at once.
- **`initialize` does not ask for confirmation.** It immediately replaces the
  registry. This is documented in the help, so it is **intended, not a defect**. Asking first, or requiring an option such as
  `--force`, might be safer.
- **Symbolic links and unusual paths.** The program compares paths without
  resolving them itself. It is unclear how the paths returned by `git2` behave
  on each supported system. JSON also cannot represent every possible Linux
  path. Saving such a path probably crashes the program.
- **Unsupported types of URL.** The help says that `download` and dependency
  URLs use HTTP or HTTPS, but the code accepts any URL that `Url` can parse.
  `Package::download` passes the URL to `git2` without checking its type. The
  project needs to decide which types to allow.
- **Platform support.** Only Linux was used for this audit. The thesis says that
  Linux and macOS are supported, but the repository contains no automated
  builds that check this.
- **Outdated dependencies.** When resolving versions, Cargo reported newer major
  versions of `clap` and newer incompatible versions of `git2` and `nanoid`.
  Being older is not a defect in itself. **No security audit was done**, so it is
  unknown whether the versions in use have known vulnerabilities.

## Problems in `module_deps_refactor_2`

**These do not affect the current code.** They matter if the branch is merged or
ported. All paths below are on `knapsac-lib/module_deps_refactor_2`. The
incompatibility with the program and the missing registry path argument were
shown by the compiler. **Everything else was found by reading, and nothing on
the branch was run.**

### Git and data safety

1. **Uploading can use the wrong remote.** `Registry::upload` in
   `src/registry/package.rs` ignores the result of `git remote add origin`. If
   `origin` already exists with a different URL, adding it fails, and the code
   **still pushes to the existing `origin`**. The registry can show a different
   URL from the one that was used.
2. **Failed operations look successful.** In the same file, `publish` and
   `upload` check whether `git` can *start*, but not whether it *succeeds*. After
   a failed commit, tag or push, the registry is still saved. For example, if
   the commit fails, `publish` can tag an older commit and save the new version.
   `Package::build` in `src/package.rs` ignores failed builds in the same way.
3. **Uploading changes history, and the tag does not follow.** `upload` uses
   `git commit --amend` on the latest commit, whatever it contains. After
   `publish`, the tag still points to the old commit. The tag is not pushed. If
   the commit being changed has already been pushed, a normal push is likely to
   fail. There is no option for a forced push.
4. **Unrelated work can be published.** Both operations run `git commit` without
   limiting it to specific files. Any other staged changes are included.
   `publish` also adds build artifacts, while the design mentions only the
   manifest and module files.
5. **Creating a package can leave it half-finished.** `Registry::package`
   creates a Git repository and directories before all modules are checked. An
   error can leave these behind. The registry on disk stays unchanged, because it
   is saved only at the end.

### Missing or incorrect behaviour

6. **Duplicate modules are lost.** When a package is created, its modules are
   stored by identifier. If two have the same identifier, one replaces the
   other. Both are then removed from `items`.
7. **The wrong dependencies can be changed.** When creating a package,
   `module_dependencies_to_package_module_dependencies` compares identifiers,
   but not source paths. A dependency on a *different* standalone module with
   the same name is changed as well.
8. **Creating a package often crashes.**
   `Registry::modules_to_package_modules` uses `create_dir` for
   `{identifier}/output`. This fails if the `{identifier}` directory does not
   exist, or if `output` already exists. Executables in the package directory
   also cause a crash, because they have no identifier. A package without
   modules is allowed.
9. **A registered package can crash source path checks.**
   `Package::has_module_source` in `src/package.rs` assumes that every source
   path is inside the package, and crashes if it is not.
   `Registry::has_module_source` uses it for paths that are not registered
   standalone modules. Adding a dependency on an unknown standalone module can
   fail in the same way.
10. **Executables cannot be removed.** `Registry::remove_item` uses
    `get_module_mut`, which returns nothing for executables. The code that should
    remove them is never reached.
11. **Adding an item again erases its data.** `Registry::add_item` in
    `src/registry/add.rs` replaces the entry, including its identifier and
    dependencies. The design does not say what
    [repeated calls](../design/command-line-interface.md#gaps-and-contradictions)
    should do.
12. **Renaming a module does not update dependencies on it.**
    `Registry::mark_as_module` has the problem described in
    [the thesis](../design/limitations-and-future-work.md#implementation-limitations).
    If the module is removed later, dependencies under its old name remain.
13. **The manifest and download are missing.** `publish` and `upload` run
    `git add manifest.json`, but no code creates or updates that file. There is
    no `download` operation.
14. **Uploading is incomplete.** A new URL is ignored if one is already stored.
    With no URL at all, the code crashes. The package's identifier is not
    updated, and the code always pushes a branch called `master`.

### Interface and format

15. **Package dependencies have no version.** `Dependency::Package` stores the
    package and module identifiers, but not the
    [version](../design/registry-format.md#dependency-entries). Package lookups
    use only the identifier, so they cannot choose between installed versions.
16. **Package modules cannot be fully resolved.** Public search results contain
    the module's sub-path, but not its package root, identifier or version. There
    is no public function that returns a package module's full output location.
    `get_dependency` returns the stored dependency. For a stray dependency,
    `dep_to_module` crashes.
17. **Versions are stored differently.** With Serde's default format, `Version`
    becomes `"NotVersioned"` or `{"SemVer":[1,0,0]}`. The design uses
    `"not_versioned"` and `"1.0.0"`. A missing `remote_location` is stored as
    `null`, instead of being left out. Empty top-level maps are left out, whereas
    the design's empty registry includes them.
18. **The registry path cannot be set.** `Registry::load` takes no path and always
    uses `knapsac_registry.json` in the home directory. This makes safe testing
    difficult, and ignores the program's `-r` option.
19. **The current program is incompatible.** With this library, it fails to
    compile with 23 errors. They include missing functions and types, a private
    module, and the change to `Registry::load`. The branch contains only the
    library, so it has no program to replace the current one.
20. **There are no tests.** The branch removed all unit tests and documentation
    tests. Most errors cause a panic, and files are still written directly.

### The older branch

`module_deps_refactor` is an ancestor of `module_deps_refactor_2`. It is a less
complete step, and **there is no reason to use it separately**:

- Much of its package code is commented out.
- Some module operations use the fixed path `/home/job/knapsac_registry.json`.
- `Registry::load` does not store the path of an existing registry, so saving it
  later fails.
- The check for dependency cycles can call itself forever. When it finds a
  registered dependency, it calls itself on the *same* module instead of the
  dependency.

These problems were found by reading.
