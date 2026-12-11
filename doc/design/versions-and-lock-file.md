# Versions and the lock file

A package's versions are its Git tags. A dependency gives a version requirement,
and KnapSaC chooses one version of each package that fits all requirements.
`KnapSaC.lock` records that choice with the commit of every package, so that a
build can be repeated. Versions never change without the developer's consent:
KnapSaC chooses new ones only when `KnapSaC.toml` asks for something that the
lock file does not give, or when the developer runs `knapsac update`. The thesis
requires this too (§6.5.3).

## Versions are tags

A version is a tag in the package's Git repository, with a version in the form
of [Semantic Versioning 2.0](https://semver.org/):

| Tag | For |
|---|---|
| `<name>-v<version>`, such as `fft-v1.2.3` | the package `<name>`, wherever it is in the repository |
| `v<version>`, such as `v1.2.3` | the package in the repository's root at that commit |

- **A repository can hold several packages** (see
  [the configuration file](configuration-file.md#packages)), so a tag with the
  name says which package it belongs to. A repository with one package in its
  root can use `v1.2.3`.
- **Other tags are ignored**, without a warning. This includes `1.2.3` without
  the `v`, `v1.2`, and versions with build metadata, such as `v1.2.3+linux`.
  Build metadata does not count when versions are compared, so two such tags
  could give the same version.
- **A tag is a version of a package only if the package is in that commit.**
  KnapSaC finds it as described in
  [the configuration file](configuration-file.md#packages):
    - **A `v<version>` tag** whose root `KnapSaC.toml` has no `[package]` with
      the package's name is skipped without a warning. In a repository with
      several packages, it is a version of the package in the root, not of the
      others.
    - **A `<name>-v<version>` tag** whose commit does not contain the package
      `<name>` is skipped with a warning, because the tag says that it should.
    - **A `KnapSaC.toml` that is not valid**, also when it is missing,
      skips the version with a warning, for both forms. A
      [symbolic link on its way](central-cache.md#symbolic-links-in-downloaded-code)
      is an error instead.
    - **A `KnapSaC.toml` that cannot be read**, because of a failure of the
      disk or the network, is an error, not a reason to skip the version. The
      error says nothing about the release, which may be fine.
    - **A package with a path dependency, or a Git dependency with `branch` or
      `rev`,** is not a valid release (see
      [the configuration file](configuration-file.md#dependencies)), so the
      version is skipped with a warning too.

  The warning names the tag and the reason. A maintainer's broken release
  therefore does not block every developer:

  ```text
  warning: skipping fft2d-v0.3.3 of https://gitlab.com/sac/numerics.git: the root KnapSaC.toml does not list fft2d
  warning: skipping v0.3.4 of https://gitlab.com/sac/fft.git: the root has no KnapSaC.toml
  warning: skipping v0.3.5 of https://gitlab.com/sac/fft.git: its KnapSaC.toml has a path dependency on utils
  ```

  The last form says "a dependency on a branch" or "a dependency on a commit"
  for `branch` and `rev`. KnapSaC only reads the `KnapSaC.toml` of the versions
  that it [tries](#choosing-versions), so it only warns about those. It warns
  about each tag at most once per command, also when it tries a version again
  after backtracking.
- **Two tags for one version of one package on different commits are an
  error**, such as `v1.2.3` and `fft-v1.2.3` when `fft` is in the root. The
  error names both tags and their commits. KnapSaC only checks this for a
  version that it tries, so an old mistake in the tags does not block a build
  that never uses that version:

  ```text
  error: two tags give version 1.2.3 of fft in https://gitlab.com/sac/fft.git
    v1.2.3      at c62d9e04f18a7b35d0e9c2a6f74b13e8d5a0c9f2
    fft-v1.2.3  at 7f3a8d1c5e2b9046a1d8e3c7b0f54a92e6c1d38b
    Ask the maintainer of fft to remove one of them.
  ```

  If both tags point to one commit, they are one version, and the lock file
  records the `<name>-v<version>` tag.

### Version requirements

A requirement has Cargo's meaning, as implemented by the `semver` crate:

| Requirement | Allows |
|---|---|
| `"1.2"` or `"^1.2"` | `>=1.2.0, <2.0.0` |
| `"0.3"` | `>=0.3.0, <0.4.0` |
| `"=1.2.3"` | exactly `1.2.3` |
| `"~1.2"` | `>=1.2.0, <1.3.0` |
| `">=1.2, <1.5"` | the range |

**Pre-release versions**, such as `1.3.0-beta.1`, only fit a requirement that
names a pre-release of the same `1.3.0` itself, such as `"1.3.0-beta.1"` or
`"=1.3.0-beta.1"`. So `"1.2"` never chooses `1.3.0-beta.1`, and
`knapsac update` never moves to a pre-release by itself. This is Cargo's rule.

### Dependencies on a branch or a commit

A Git dependency can give a branch or a commit instead of a version (see
[the configuration file](configuration-file.md#dependencies)):

```toml
fft = { git = "https://gitlab.com/sac/fft.git", branch = "main" }
blas = { git = "https://gitlab.com/sac/numerics.git", rev = "3147391d946bb4b6c68edd901f2add6ac1f31f8c" }
```

- **Only the project and its path dependencies may have them**, as for path
  dependencies. A package from the index or from Git always depends on
  versions, so that its users get a reproducible choice.
- **`rev` is a full commit.** KnapSaC fetches it directly, which works on
  GitHub and GitLab (see [the central cache](central-cache.md#downloading-a-version)).
- **A branch is locked to a commit.** The lock file stores the commit, and the
  branch only moves on with `knapsac update`.
- **Such a package has no version.** Requirements of other packages on it are
  not checked, and KnapSaC prints a warning that names them (see
  [where a package comes from](#where-a-package-comes-from)).
- **Its own dependencies follow the rules for releases.** It is a package from
  Git, so a path dependency or a Git dependency with `branch` or `rev` in its
  `KnapSaC.toml` is an error. It has only one commit, so unlike a version from a
  tag it cannot be skipped. The error names the package, its commit and the
  dependency.

## Where a package comes from

A build uses one version of each package, so it also uses one source for each
name: the index, one Git repository, or one path.

- **The project decides.** If the project declares a dependency, its source is
  used for the whole build, also where other packages depend on that name.
  Their requirements are still checked against the version that is chosen. A
  path dependency, or a Git dependency on a branch or commit, has no version.
  For those, the requirements of other packages are not checked, and KnapSaC
  prints a warning that names them. So a developer can replace a package deep
  in the tree with a local copy that has a fix, as Cargo's `[patch]` does.
- **A dependency on the project's own name is the project**, whatever source
  it declares. The project has no version, so its requirement is not checked
  either, with the same warning.
- **The warning** names the package that has the requirement, with its
  version, and the source that the project uses. KnapSaC prints it on every
  command that uses the lock file, also when the lock file fits, so that it
  reminds the developer as long as the replacement is there. It is printed
  after the versions are chosen, or after KnapSaC finds that the lock file
  fits, and only for packages in the result, so a version that was tried and
  then left does not cause it:

  ```text
  warning: solvers 1.0.0 requires fft ^0.3, which is not checked: matrix uses fft from ../fft
  warning: viewer 0.2.0 requires plot ^1.0, which is not checked: matrix uses plot from https://github.com/someone/plot.git, branch main
  warning: solvers 1.0.0 requires matrix ^2.0, which is not checked: matrix is the project
  ```
- **Otherwise, all declarations of a name must agree.** Two path dependencies
  of the project that give different sources, or two packages from the index or
  Git that do, are an [error](#another-source). KnapSaC finds it after
  choosing the versions, when the result has two sources for one name, and
  does not try other versions to avoid it, as for a
  [module clash](#a-module-in-two-packages).
- **Two declarations with the same normalized URL** (see
  [the central cache](central-cache.md#keys)) are the same source. A package
  from the index is the same source as a Git dependency on the URL that the
  index gives.
- **A path is one directory, found as text.** KnapSaC joins a relative path
  to the directory of the `KnapSaC.toml` that declares it, and removes `.` and
  `..` from the result as text, without resolving symbolic links: `a/link/../b`
  is `a/b`, also when `link` points elsewhere. Two path dependencies are the
  same source when these directories are equal, so two different paths to one
  directory through symbolic links are two sources. KnapSaC uses this
  directory for everything: comparing, reading its `KnapSaC.toml`, the lock
  file's `relative-path` and building. Cargo does the same.
- **A branch or a commit is part of the source.** Two path dependencies of the
  project that declare one Git package with different `branch` or `rev` values
  disagree, even with the same URL, because a build can use only one commit of
  the package. A version requirement and a `branch` or `rev` on one URL
  disagree too.
- **A package's name is unique in a build.** The lock file therefore refers to
  packages by name.

## The lock file

KnapSaC writes `KnapSaC.lock` next to the project's `KnapSaC.toml`. It is in
Git, so that everyone who builds the project uses the same source code. Only
the project's lock file is used. The lock files of dependencies, also of path
dependencies, are ignored, as in Cargo.

### An example

For the project `matrix`, which depends on `fft` from the index, on `blas` from
a repository with several packages, on `utils` from a path, and on `plot` from a
branch:

```toml
# Written by KnapSaC. Do not edit.
version = 1

[[package]]
name = "blas"
source = "git"
git = "https://gitlab.com/sac/numerics.git"
dir = "libs/blas"
version = "1.4.1"
tag = "blas-v1.4.1"
commit = "3147391d946bb4b6c68edd901f2add6ac1f31f8c"
dependencies = []

[[package]]
name = "fft"
source = "index"
git = "https://gitlab.com/sac/fft.git"
dir = "."
version = "0.3.2"
tag = "v0.3.2"
commit = "a4e17c3b90d25f68e1b7c4a09d3f62e85b1c7a40"
dependencies = ["blas"]

[[package]]
name = "matrix"
dependencies = ["blas", "fft", "plot", "utils"]

[[package]]
name = "plot"
source = "git"
git = "https://github.com/someone/plot.git"
dir = "."
branch = "main"
commit = "5d2b8f1e9a7c3b6d4e2f0a8c6b4d2e0f8a6c4b2d"
dependencies = []

[[package]]
name = "utils"
relative-path = "../utils"
dependencies = []
```

### Fields

`version` at the top is the format of the file. A lock file with another format
is an error that says that another version of KnapSaC wrote it. Until the first
release, the format can change without converting older files (see
[unplanned work](../dev/unplanned-work.md#before-the-first-release)).

Each `[[package]]` is one package in the build, including the project itself:

| Field | For | Meaning |
|---|---|---|
| `name` | all | The package's name. |
| `source` | index, Git | `"index"` or `"git"`: how the project's `KnapSaC.toml` or a dependency declared it. A package that one package declares from the index and another with `git` on the same URL is `"index"`, because the index then decides where it is. |
| `git` | index, Git | The URL of the repository. For a package from the index, the URL that the index gave, which changes when the [repository moves](package-index.md#identity-and-location). |
| `dir` | index, Git | The package's directory in the repository at the locked commit, found through the root `KnapSaC.toml`. `.` is the root. |
| `version`, `tag` | versions | The chosen version, and the tag that gave it. |
| `branch` | branches | The branch of a dependency with `branch`. |
| `commit` | index, Git | The full commit. A dependency with `rev` has only this field besides `source`, `git` and `dir`. |
| `relative-path`, `absolute-path` | paths | The package's directory. A relative path is relative to the project's directory. |
| `dependencies` | all | The names of the packages that it depends on. |

The project itself has only `name` and `dependencies`.

- **The file is sorted**, so that the same choice gives the same file: packages
  by name, and the names in `dependencies` too. KnapSaC writes the fields in the
  order of the table.
- **Writing never leaves a partly written file.** KnapSaC writes the temporary
  file `.KnapSaC.lock.tmp` next to it and renames it. A leftover of an
  interrupted write is removed before writing, and
  [fingerprints](building-and-running.md#fingerprints-what-changed-in-target)
  leave it out, so it never makes a module build again.
- **A lock file that people changed** is read like any other. If it no longer
  fits, KnapSaC chooses again, as described below. A lock file that cannot be
  read is an error that suggests removing it.

### Checks when it is read

The lock file is in Git and can change in a pull request, and its `commit` and
`dir` become paths in the [central cache](central-cache.md#layout). So
KnapSaC checks every field when it reads the file. A field that fails a check
makes the file one that cannot be read, with an error that names the package
and the field:

- **Each entry has the fields of its kind** in the [table](#fields), and no
  others: the project only `name` and `dependencies`; a path dependency one of
  `relative-path` and `absolute-path`; and a package from the index or Git
  `source`, `git`, `dir` and `commit`, with `version` and `tag` together, or
  `branch`, or neither for a `rev`. A missing field, a field of another kind
  and an unknown field are all errors.
- **`source`** is `"index"` or `"git"`, and a package from the index has a
  version, because the index only gives versions.
- **`name` and each name in `dependencies`** follow the
  [rules for names](configuration-file.md#general-rules). Two packages with the
  same name, and a name that is twice in one `dependencies`, are errors.
- **Exactly one entry is the project**, and every name in `dependencies` is
  the `name` of a `[[package]]` in the file.
- **`git`** is a URL that KnapSaC [allows](central-cache.md#urls).
- **`commit`** is 40 or 64 lowercase hexadecimal digits.
  [`rev`](configuration-file.md#dependencies) is made lowercase when
  `KnapSaC.toml` is read, so the two compare exactly.
- **`dir`** is `.` or a relative path with `/`, without `..`, `.` or empty
  parts, and without a `/` at the start or the end.
- **`version`** is a valid version without build metadata, and `tag` gives
  that version for the package (see [versions are tags](#versions-are-tags)).
  So a `v<version>` tag is only accepted when `dir` is `.`.
- **`tag` and `branch`** are valid Git ref names, by the rules of
  `git check-ref-format`, which KnapSaC checks itself. They are used in
  `refs/tags/<tag>` and `refs/heads/<branch>`. A `branch` in `KnapSaC.toml`
  follows the same rules.
- **`relative-path` and `absolute-path`** follow the rules for paths in
  [`[dependencies]`](configuration-file.md#dependencies).

## Choosing versions

KnapSaC chooses a version for every package that the project needs, directly
or through other packages:

- **The highest version that fits all requirements** is chosen for each
  package. If that leads to a conflict further on, KnapSaC tries other versions
  (backtracking). It uses an algorithm like PubGrub, which explains a conflict
  as a chain of reasons, as in the [examples](#conflicts). The
  [conventions](../dev/conventions.md#the-crate) name the crate.
- **A version that is not valid is skipped before it is tried**, with its
  warning, such as a tag whose commit has no `KnapSaC.toml` or does not
  contain the package. It never appears in a conflict report, also not in a
  range of versions such as `1.2.0 to 1.4.1`, which only counts the versions
  that were not found to be skipped.
- **Two tags of one version on different commits** are an
  [error](#versions-are-tags) only when KnapSaC tries that version.
- **Locked versions are preferred.** A package that is in the lock file keeps
  its version and commit as long as it fits, also when newer versions exist.
- **The dependencies of each version** come from its `KnapSaC.toml`. To read
  it, KnapSaC needs the file at that version's commit, and does not download
  the whole version: it uses a
  [manifest entry](central-cache.md#reading-the-configuration-of-a-version) in
  the central cache. KnapSaC only downloads these for the versions that it
  actually tries, which are usually only the highest one.
- **Features play no part.** A version that lacks a
  [feature](configuration-file.md#features) that a dependency asks for is
  still chosen, and the build then stops with an error. The lock file does not
  record features.
- **The versions of a package** come from `git ls-remote --tags` (see
  [the central cache](central-cache.md#listing-the-versions-of-a-package)),
  once per repository per command.
- **A module clash is not avoided by trying other versions.** It is an
  [error](#a-module-in-two-packages) once the versions are chosen, because
  finding the modules of a version needs all its source code.

### When the lock file changes

`knapsac build` and `knapsac run` first check that the lock file still fits the
`KnapSaC.toml` files of the project and its path dependencies, and the
`KnapSaC.toml` of every locked package:

- every dependency that they declare has a package in the lock file with that
  name, the same source, and a version that fits its requirement, or the same
  branch or `rev`;
- the `dir` of every package from the index or Git is the directory that the
  root `KnapSaC.toml` at its commit gives for its name, read from the
  [manifest entry](central-cache.md#reading-the-configuration-of-a-version);
- the `dependencies` of every package in the lock file are the names that its
  `KnapSaC.toml` declares, at the locked commit or on disk for a path
  dependency;
- every package in the lock file is still needed.

The `dir` is found again rather than trusted, because the lock file can change
in a pull request: a `dir` that points to another package in the same
repository would otherwise build that package's code under this name. A `dir`
that differs, or a name that the root `KnapSaC.toml` no longer lists, makes the
lock file one that does not fit.

If the lock file fits, nothing changes, and KnapSaC uses the network only to
download locked versions that are not in the cache. If it does not fit, because
a dependency was added or removed, or a requirement or source changed, KnapSaC
chooses again, keeps every locked package that still fits, removes the packages
that are no longer needed, and writes the lock file. It prints each change, as
`knapsac update` does. Without a lock file, it chooses every version. Both
commands take the [project lock](building-and-running.md#the-project-lock)
before they read the lock file, so two commands in one project never both
write it.

**`--locked`** makes `knapsac build` and `knapsac run` fail instead of changing
the lock file, with an error that says what does not fit. This is meant for CI.

- **When the lock file no longer fits,** the error gives the first reason
  that KnapSaC found:

  ```text
  error: KnapSaC.lock no longer fits, and --locked does not allow changing it
    matrix requires fft ^2, but KnapSaC.lock has fft 1.0.0
    Run `knapsac build` without --locked, and commit the changed KnapSaC.lock.
  ```

- **Without a lock file,** `--locked` is an error, as in Cargo, because
  KnapSaC would have to write one:

  ```text
  error: there is no KnapSaC.lock, and --locked does not allow writing one
    Run `knapsac build` without --locked, and add KnapSaC.lock to Git.
  ```

- **When the index gives a new URL** for a locked package (see
  [the package index](package-index.md#identity-and-location)), `--locked`
  fails too, and suggests `knapsac update <name>`, which writes the new URL:

  ```text
  error: the index gives a new URL for fft, and --locked does not allow writing it
    KnapSaC.lock:  https://gitlab.com/sac/fft.git
    the index:     https://github.com/sac/fft.git
    Run `knapsac update fft` to use the new URL.
  ```

### `knapsac update`

```text
knapsac update [<name>...] [--dry-run]
```

| Form | Effect |
|---|---|
| `knapsac update` | Choose every version again, as if there were no lock file. |
| `knapsac update <name>...` | Choose these packages again, and add packages that they now need. Every other package keeps its locked version. If that is not possible, the error names the packages that would also have to change. |
| `--dry-run` | Show the changes, but do not write the lock file. |

- **With names, every other locked package is offered only its locked
  version.** Packages that are not in the lock file are offered all their
  versions. If no choice fits, the error is the [conflict](#conflicts) report,
  followed by the command that would also choose the locked packages in it
  again:

  ```text
  error: no version of fft fits all requirements
    matrix depends on fft ^0.3
    blas 1.5.0 depends on fft ^0.4
    So matrix cannot use blas 1.5.0 together with fft ^0.3.
    To change these too, run `knapsac update blas fft`.
  ```

- **Each name must be a package in the build:** in the lock file, or, without
  one, in the result. Otherwise it is an error before anything is written:

  ```text
  error: fftw is not a package in the build of matrix
  ```

  Naming the project or a path dependency is allowed, and changes nothing,
  because they have no version.

- **It prints each change:**

  ```text
  Updating fft v0.3.2 -> v0.3.4
  Updating plot main 5d2b8f1e -> 0a9c7e5b
  Adding window v0.1.0
  Removing oldfft v0.2.9
  ```

  A [moved tag](#a-moved-or-missing-tag) that it accepts keeps its version and
  shows both commits. A version that keeps its commit but gets another tag,
  such as when the maintainer adds `fft-v1.0.0` on the commit of `v1.0.0`,
  shows both tags:

  ```text
  Updating fft v1.0.0 5d2b8f1e -> 0a9c7e5b
  Updating fft v1.0.0 (tag v1.0.0 -> fft-v1.0.0)
  ```

- **It never changes `KnapSaC.toml`.** To move to a version that the
  requirement does not allow, the developer changes the requirement. To choose
  an exact version, the developer writes `=` in the requirement.
- **It is the developer's consent** for everything that it changes, including a
  [moved tag](#a-moved-or-missing-tag).
- **It holds the [project lock](building-and-running.md#the-project-lock),**
  also with `--dry-run`, so that it never reads or writes `KnapSaC.lock` while
  another command in the project does.

### A moved or missing tag

When KnapSaC contacts a remote and a locked tag
[no longer points to the locked commit](central-cache.md#a-moved-tag), it stops
with an error that names the repository, the tag and both commits, and suggests
`knapsac update <name>`. That command accepts the new commit, or chooses
another version. If the locked commit is in the cache, KnapSaC uses it without
contacting the remote, and notices nothing.

If a locked tag no longer exists and the version is not in the cache, the error
says so and suggests `knapsac update <name>` too.

**Choosing again** after the lock file no longer fits lists the tags of every
locked package that it keeps. A locked tag that moved or is gone then gives the
same errors, also when the locked commit is in the cache. Only `knapsac update`
without names, or `knapsac update` with the package's name, accepts it: it then
uses the new commit of the tag, or chooses another version.

## Conflicts

Every conflict is an error that stops the command before anything is built.
The error names the packages involved, and how the project depends on them.

### No version fits

```text
error: no version of fft fits all requirements
  matrix depends on fft ^0.3
  matrix depends on blas ^1.2
  blas 1.2.0 to 1.4.1 depend on fft ^0.4
  So matrix cannot use blas ^1.2 together with fft ^0.3.
```

### No known version fits

A requirement that none of the package's known versions fits is an error with
the versions that exist, as a count and a range:

```text
error: no version of fft fits ^0.5
  matrix → solvers depends on fft ^0.5
  https://gitlab.com/sac/fft.git has 12 versions, 0.1.0 to 0.3.4
```

A repository without versions gives `has no versions`. If versions fit, but
all of them were [skipped](#versions-are-tags), a last line says so:

```text
  0.5.0 and 0.5.1 fit, but were skipped (see the warnings above)
```

### Another source

```text
error: two sources for package fft
  matrix → solvers depends on fft from the index (https://gitlab.com/sac/fft.git)
  matrix → plot depends on fft from https://github.com/someone/fft.git
  A build uses one package per name. Declare fft in matrix's KnapSaC.toml to
  choose its source.
```

The same error is given for one URL with two branches:

```text
error: two sources for package plot
  matrix → utils depends on plot from https://github.com/someone/plot.git, branch main
  matrix → viewer depends on plot from https://github.com/someone/plot.git, branch dev
  A build uses one package per name. Declare plot in matrix's KnapSaC.toml to
  choose its source.
```

### A module in two packages

`sac2c` knows a module only by its name (see
[the SaC compiler](sac-compiler-integration.md#modules-and-programs)), so two
packages in one build must not contain a module with the same name. KnapSaC
knows the modules of a package from its
[library](configuration-file.md#library) when its source code is in the
cache. It checks this on every build, after choosing the versions or finding
that the lock file fits, because a path dependency can get a new module while
the lock file still fits.

**Names are compared without case**, as within one package: `Fft` and `FFT`
clash too, because on a file system that ignores case their trees and
libraries would be one file. The error then names both forms, as in
`module Fft (also FFT) is in two packages`.

```text
error: module Fft is in two packages
  fft 0.3.2, src/Fft.sac            (matrix → fft)
  fastfourier 1.0.0, lib/Fft.sac    (matrix → solvers → fastfourier)
  A build can use only one module called Fft. You can:
  - remove or replace a dependency at the top of a chain: fft or solvers in matrix;
  - require another version with "=", if one is known not to have this module;
  - ask a maintainer to rename the module.
```

### A module that `sac2c` finds itself

A package's module must not have the name of a module that `sac2c` finds
through `sac2crc`, because the result would then depend on the
[search order](sac-compiler-integration.md#the-search-order). When it builds,
KnapSaC:

1. asks `sac2c -t <target> -C` for `TREE_OUTPUTDIR`, `TREEPATH`, `TARGET_ENV`,
   `SBI`, `VARIANT` and `TREE_DLLEXT`, and reads the environment variable
   `SAC_TREE_PATH`;
2. lists the trees, `tree/<TARGET_ENV>/<SBI>/lib<module>Tree<variant><ext>`, in
   these directories, except `.`, which
   [building](building-and-running.md) keeps empty. `<variant>` is `VARIANT`
   and `<ext>` is `TREE_DLLEXT`. Trees without the variant are listed too,
   because `sac2c` [falls back](sac-compiler-integration.md#targets) to them.
   `TREE_OUTPUTDIR`, `TREEPATH` and `SAC_TREE_PATH` are split on `:`. Empty
   and relative entries
   are left out, because `sac2c` runs in an
   [empty directory](building-and-running.md#the-working-directory), where they
   find nothing, and a directory that does not exist is skipped, all without a
   warning;
3. adds the [compiler's own modules](sac-compiler-integration.md#the-compilers-own-modules),
   `sacprelude` and `rterror`, and their forms with `_d`.

A package module with one of these names, also in the project itself, is an
error. Names are compared without case here too, for the same reason:

```text
error: module Array in package mathx is also found by sac2c
  mathx 2.0.0, src/Array.sac        (matrix → mathx)
  sac2c would load /usr/local/libexec/sac2c/2.1.0/tree/host/seq/libArrayTree.so
  Ask the maintainer of mathx to rename the module.
```

For a module of the project itself, the last line is `Rename the module.`
For one of the compiler's own modules, the line about the tree is
`sac2c loads its own module sacprelude for every program`.

This check happens when building, not when choosing versions, because it
depends on the machine and not on the lock file.

`TARGET_ENV`, `SBI`, `VARIANT` and `TREE_DLLEXT` become parts of paths, so a
value that contains `/` or is `..` is an error that names the setting and its
value, and so is an empty value, except for `VARIANT`:

```text
error: sac2c -t seq -C SBI gives "../seq", which cannot be part of a path
```

### Cycles

Packages can depend on each other in a cycle, such as `a → b → a`, as long as
their modules do not. Then the packages cannot be built one after the other,
and [building](building-and-running.md) builds the modules in order instead.
`sac2c` cannot compile modules that use each other, because compiling each one
needs the tree of the other. This was checked with two modules that use each
other, which do not compile in either order. A cycle between modules is
therefore an error that shows the cycle:

```text
error: modules depend on each other in a cycle
  A (package a) uses B (package b)
  B (package b) uses A (package a)
```

## Not chosen

- **Tags without `v`, such as `1.2.3`.** One form is easier to explain, and
  the `v` separates the name from the version in `fft-v1.2.3`.
- **Tags by directory, such as `libs/blas/v1.2.3`**, as in Go. The directory
  of a package can change between versions; its name cannot.
- **A checksum of the source code** in the lock file, as Cargo has. The commit
  already identifies the source code.
- **`--precise`**, Cargo's option to update to an exact version. `=` in
  `KnapSaC.toml` does this.
- **Choosing other versions to avoid a module clash.** That needs all the
  source code of every version that is tried.
- **A version field in `KnapSaC.toml`** (see
  [the configuration file](configuration-file.md#package)).
