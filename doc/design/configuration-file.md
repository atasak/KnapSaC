# The configuration file

`KnapSaC.toml` describes a package: its name, its library, its executables and
its dependencies. People write it, and it is in Git. KnapSaC changes it only
when asked to, and keeps everything else in it. The versions that are actually
used are in the [lock file](versions-and-lock-file.md).

Every project is a package, so every project has a `KnapSaC.toml` in its root
directory. `knapsac init` [creates one](#knapsac-init).

## An example

```toml
[package]
name = "matrix"

[library]
dirs = ["src/linalg", "src/solvers"]

[[executable]]
name = "bench"
main = "src/bench.sac"

[dependencies]
fft = "0.3"
blas = { git = "https://gitlab.com/sac/numerics.git", version = "1.2" }
utils = { relative-path = "../utils" }
```

This package has a library with the modules of two directories, and one
executable. It depends on `fft` from the
[package index](package-index.md), on `blas` from a Git repository that holds
several packages, and on `utils`, which is next to the project on this machine.

## General rules

- **The format is TOML.** The file is always called `KnapSaC.toml`.
- **Unknown tables and fields are errors**, with the line and the field. A
  misspelled `[dependecies]` must not silently remove every dependency.
- **Paths** in the file use `/`, and are relative to the directory of the
  `KnapSaC.toml` that contains them, except `absolute-path`. A relative path
  must stay inside the package (no `..`), except `relative-path`.
- **Names** of packages and executables consist of lowercase ASCII
  letters, digits, `-` and `_`. They start with a letter and are at most 64
  characters long. Names are compared exactly.
- **`exec` is not a package name,** because
  [`knapsac debug exec/<name>`](building-and-running.md#knapsac-debug) means
  an executable of the project. This also applies to `knapsac init --name`
  and to the [package index](package-index.md#the-file), whose names follow
  these rules. An executable may be called `exec`.

## `[package]`

| Field | Required | Meaning |
|---|---|---|
| `name` | yes | The package's name. A dependency on the package uses this name. |
| `build` | no | The package's [build script](building-and-running.md#build-scripts), a file in the package. |
| `build-in` | no | Only with `build`: the directory in the package where the build script runs. Without it, the script runs in an empty directory. |

```toml
[package]
name = "matrix"
```

```toml
[package]
name = "fft"
build = "build.sh"
build-in = "c"
```

- **`build` names a regular file** inside the package, not a symbolic link and
  without one on its way from the package's directory, as for an executable's
  `main`. It does not need to be executable: KnapSaC reads its first line to
  decide how to run it.
- **`build-in` names a directory** inside the package, with the same rules. It
  must not be, contain or lie inside `target/` or `.git/`. The script may
  read files there, but must not change them (see
  [build scripts](building-and-running.md#build-scripts)).

**There is no `version` field.** A package's versions are its Git tags (see
[versions](versions-and-lock-file.md)). A field could disagree with the tag, such
as a tag `v1.3.0` on a commit whose file says `1.2.0`. The project itself and a
path dependency need no version.

## `[packages]`

A Git repository can hold several packages, each in its own directory with its
own `KnapSaC.toml`. The `KnapSaC.toml` in the repository's root lists them, so
that KnapSaC can find a package by its name:

```toml
# KnapSaC.toml in the root of https://gitlab.com/sac/numerics.git
[package]            # optional: a package in the root itself
name = "numerics"
# …

[packages]           # the other packages in this repository
fft2d = "fft2d"
blas = "libs/blas"
```

Each key is a package's name, and each value its directory, relative to the
root. The directory must be inside the repository, and must not be `.`. The
name of the root's own `[package]` must not be a key, because the root would
always be found first and the entry would never be used.

- **The file is read at each commit**, so a package can move between versions.
  To find package `<name>` at a commit, KnapSaC reads the root `KnapSaC.toml`.
  If its `[package]` is called `<name>`, the package is in the root. If
  `[packages]` lists `<name>`, it is in that directory, and the `name` in that
  directory's `KnapSaC.toml` must be `<name>`. Otherwise the package is not in
  that commit (see [versions](versions-and-lock-file.md#versions-are-tags)).
- **A root file may have only `[packages]`**, without `[package]`. It then
  describes no package, only where the packages are, and cannot be built. This
  is not a workspace: the packages are not built together. A command in such a
  project is an error, which names the packages in `[packages]`, sorted by
  name, or leaves out that line if there are none:

  ```text
  error: `/home/me/numerics/KnapSaC.toml` has no [package], so it describes no package to build
    It lists the packages blas and fft2d. Run KnapSaC in the directory of one of them.
  ```

  With one package, the line is
  `It lists the package blas. Run KnapSaC in its directory.`

  `knapsac update` takes the
  [project lock](building-and-running.md#the-project-lock) before it reads
  `KnapSaC.toml`, so it may leave `target/build.lock` in such a directory. This
  is accepted: `target/` is ignored by Git in projects made with
  `knapsac init`.
- **A repository with one package in its root** needs no `[packages]`.
- **`[packages]` is only used in the root of a repository** that KnapSaC
  downloads. In other files, including the project's own, KnapSaC ignores it.

The [package index](package-index.md) and a Git dependency therefore give only
a package's repository, not its directory.

## The library and the executables

A package declares its library and each executable that it contains. KnapSaC
does not guess them from the directory layout, as Cargo does. **A package has a
library, one or more executables, or both.** A `KnapSaC.toml` with `[package]`
and neither is an error.

### `[library]`

A package has at most one library: the modules that a dependency on the package
gives. The library has no name of its own. Messages call it the library of
the package, such as "the library of `matrix`".

| Field | Required | Meaning |
|---|---|---|
| `dirs` | yes | Where the library's modules are: a `.sac` file, a directory, or a list of `.sac` files and directories. |

```toml
[library]
dirs = "src"
```

```toml
[library]
dirs = ["src/linalg", "src/solvers", "contrib/Blas.sac"]
```

- **The modules are one flat set.** KnapSaC lists every `.sac` file in each
  directory, also in subdirectories, and puts these files and the listed `.sac`
  files together. Other files in the directories, such as headers and
  `README.md`, are left out. The directories only organize the files: a SaC
  module name is one identifier, without any nesting, so
  `src/linalg/solve/Solve.sac` is the module `Solve`. KnapSaC translates a
  module's name into its location, the package and the file.
- **Every file `<Module>.sac` in the set is a module called `<Module>`.** A
  module's name is an ASCII letter followed by letters, digits and `_`, at most
  64 characters, because it becomes part of paths in the
  [cache](central-cache.md#layout) and in `target/`. A `.sac` file whose name
  does not fit is an error, and so is an entry of `dirs` that is a file that
  does not end in `.sac`. `sac2c` warns when module `Foo` is not in a file
  called `Foo.sac` (`FMGRsetFileNames` in `global/filemgr.c`), so KnapSaC can
  know the module names before it builds anything. It needs them to detect
  [clashes](versions-and-lock-file.md#a-module-in-two-packages).
- **A file in the set that is not a module is an error**, which
  the build reports when `sac2c` makes no tree for it.
- **C files are not declared.** KnapSaC compiles the C file of each object that
  a module's `#pragma linkobj` names (see
  [C files](building-and-running.md#c-files)), or takes the object from the
  package's [build script](building-and-running.md#build-scripts).
- **Symbolic links are not followed.** A symbolic link, or any other file that
  is not a regular file or a directory, in one of the library's directories is an error
  that names it. So is an entry of `dirs` or an executable's `main` that is a
  symbolic link, or that has one on its way from the package's directory. A
  link could otherwise make KnapSaC build a file outside the package.
- **The entries of `dirs` must not overlap**: no entry is in, or equal to,
  another entry. A list is not empty; a package without a library leaves out
  `[library]`.
- **The library stays in its own files.** An entry of `dirs` must not contain
  `..`, as for every [path](#general-rules), so it cannot leave the package's
  directory. A directory in `dirs` must not be, contain or lie inside the
  package's `target/` or `.git/`, where a `.git` file counts too, and must not
  contain a subdirectory with its own `KnapSaC.toml`. These
  are errors that name the directory, because the listing would otherwise take
  in built files or the modules of another package. So `dirs = "."` is an error
  in every package that has been built or is a Git repository.
- **Module names are unique in the package**, also when the files are in
  different subdirectories. Two names that differ only in case, such as `Foo`
  and `foo`, are not allowed either, because on a file system that ignores
  case, as macOS does by default, their entries in the cache would be one
  directory. Both are errors when `KnapSaC.toml` is read, before anything is
  built:

  ```text
  error: the library of matrix has two modules Foo: src/a/Foo.sac and src/b/Foo.sac
  ```

### `[[executable]]`

An executable is built from one program.

| Field | Required | Meaning |
|---|---|---|
| `name` | yes | The executable's name, unique in the package. |
| `main` | yes | The SaC file with the program. |
| `profile` | no | The [profile](#profiles) that the executable is built with, unless `--profile` is given. |

```toml
[[executable]]
name = "bench"
main = "src/bench.sac"
profile = "release"
```

`main` must not be one of the library's files, because every file there is a
module. A program can use the modules of its own package's library.

## Profiles

A profile is a named list of options for `sac2c`:

```toml
[profile.release]
sac2c = ["-O3", "-maxoptcyc", "20"]

[profile.checks]
sac2c = ["-check", "c", "-cppI", "include"]
```

| Field | Required | Meaning |
|---|---|---|
| `sac2c` | yes | The options, one word per string, as on the command line. |

- **The name follows the [rules for package names](#general-rules).** `default` is not allowed,
  because `--profile default` means no profile.
- **The `profile` of an executable** must name a profile of the same
  `KnapSaC.toml`.
- **The options are checked only when the profile is used,** against the
  options that KnapSaC knows. A profile may not contain `-t` or `-target`.
  Relative paths of `-E` and `-cppI` are relative to the package's directory.
- **Only the project's profiles are used.** Those of dependencies are ignored.

How profiles are chosen and built is on
[options for `sac2c`](sac2c-options.md#profiles).

## `[dependencies]`

Each key is the name of a package, and must equal the `name` in that package's
`[package]` table. A dependency cannot be renamed, because `sac2c` knows modules
only by their name, so a different name would only hide which package is meant.

A dependency gives **the package's library**, and never its executables. A
dependency on a package without a library is an error, reported when KnapSaC
reads that package's `KnapSaC.toml` for the chosen version, with the chain of
packages that leads to it:

```text
error: tool 1.0.0 has no library, so it cannot be a dependency
  matrix → solvers depends on tool
```

Which modules a program uses is decided by `use` and `import` in the SaC code.
[Clashes](versions-and-lock-file.md#a-module-in-two-packages) are checked across all modules of a
package.

A dependency comes from one of three places:

| Source | Example | Version |
|---|---|---|
| The package index | `fft = "0.3"`, or `fft = { version = "0.3" }` | required |
| A Git repository | `fft = { git = "https://gitlab.com/x/fft.git", version = "0.3" }` | required, or `branch` or `rev` |
| A path on this machine | `utils = { relative-path = "../utils" }` or `utils = { absolute-path = "/home/me/utils" }` | none |

| Field | Meaning |
|---|---|
| `version` | A version requirement, with Cargo's meaning: `"1.2"` means `^1.2`, and `=` gives an exact version (see [versions](versions-and-lock-file.md#version-requirements)). |
| `git` | The URL of the Git repository: an `https`, `ssh`, `git` or `file` URL, an scp-like URL such as `git@github.com:sac/fft.git`, or an absolute path (see [URLs](central-cache.md#urls)). |
| `branch` | Only with `git`, instead of `version`: a branch (see [versions](versions-and-lock-file.md#dependencies-on-a-branch-or-a-commit)). It must be a valid ref name, by the rules of `git check-ref-format`, as in the [lock file](versions-and-lock-file.md#checks-when-it-is-read). |
| `rev` | Only with `git`, instead of `version`: a full commit, 40 or 64 hexadecimal digits. KnapSaC makes it lowercase when it reads it, as Git writes commits. |
| `relative-path` | The package's directory, relative to the directory of this `KnapSaC.toml`. |
| `absolute-path` | The package's directory, as an absolute path. |

- **A dependency from the index** gets the location of its repository from the
  [package index](package-index.md).
- **A dependency from the index or from Git** is found in its repository
  through the root `KnapSaC.toml` (see [`[packages]`](#packages)), and uses the
  tags of that repository as versions (see
  [versions](versions-and-lock-file.md#versions-are-tags)).
- **A path dependency** is used as it is on disk, with no version. It must have
  its own `KnapSaC.toml`.
- **Only the project and its path dependencies may have path dependencies, or
  Git dependencies with `branch` or `rev`.** A version of a package from the
  index or from Git with one of these is not a valid release, and is
  [skipped with a warning](versions-and-lock-file.md#versions-are-tags); a Git
  dependency on a branch or commit with one is an error: a path would not exist
  on another machine, and a released package must give its users versions. Packages in one
  repository that depend on each other do so through the index or through Git,
  with a version.
- **Exactly one of** `git`, `relative-path` and `absolute-path` may be given,
  or none for a package from the index. With `git`, exactly one of `version`,
  `branch` and `rev` is given.
- **The project decides where a package comes from** when declarations
  disagree (see [versions](versions-and-lock-file.md#where-a-package-comes-from)).

Modules that `sac2c` finds through `sac2crc`, such as the standard library, are
not declared.

## Not in the first version

- **Options for single packages.** Options for `sac2c` apply to every module of
  a build (see [options for `sac2c`](sac2c-options.md)).
- **Workspaces** of several packages that are built together. Packages that are
  developed together use path dependencies. Workspaces are in
  [unplanned work](../dev/unplanned-work.md#later-features).

## `knapsac init`

```text
knapsac init [--path <dir>] [--name <name>] [--lib] [--no-git] [--existing-project]
```

`knapsac init` makes a directory into a new project.

| Option | Meaning |
|---|---|
| `--path <dir>` | The project's directory. The default is the current directory. `.` and `..` in it are removed as text first, so `new/..` is the current directory, also when `new` does not exist. If it does not exist, KnapSaC creates it, together with any missing parent directories. |
| `--name <name>` | The package's name. The default is the base name of the project's directory. If that is not a valid name, the error suggests `--name`. |
| `--lib` | Create a library instead of an executable. |
| `--no-git` | Do not run `git init`. |
| `--existing-project` | Add the project to a directory that is not empty, without asking. |

### What it creates

Without `--lib`, for the name `matrix`:

```toml
# KnapSaC.toml
[package]
name = "matrix"

[[executable]]
name = "matrix"
main = "src/main.sac"

[dependencies]
```

```c
// src/main.sac
int main()
{
    return 42;
}
```

With `--lib`, a library with one module instead. The module's name is the
package's name in CamelCase: each part between `-` and `_` starts with a
capital, so `my-matrix` becomes `MyMatrix`.

```toml
# KnapSaC.toml
[package]
name = "my-matrix"

[library]
dirs = "src"

[dependencies]
```

```c
// src/MyMatrix.sac
module MyMatrix;

export all;

int answer()
{
    return 42;
}
```

### Git

Unless `--no-git` is given, KnapSaC runs `git init` in the project's directory,
unless that directory is already inside a Git working tree. If `git` cannot
tell whether it is, for example because of a `.git` file that points nowhere
or a bare repository, `init` stops with the error of `git` before it changes
anything.

The project's build directory, `target/` (see
[building](building-and-running.md#in-target)), is ignored by Git:

- **An existing `.gitignore`** in the project's directory gets the line
  `/target/` if it does not have it yet. This also happens with `--no-git`, and
  when the directory is inside a Git working tree, so that KnapSaC did not run
  `git init`.
- **Without a `.gitignore`**, KnapSaC writes one with the line `/target/`, but
  only when it ran `git init`.

`KnapSaC.lock` is not ignored, because it belongs in Git.

### A directory that is not empty

An empty directory is used without asking. If the directory is not empty,
KnapSaC asks whether to add the project to it. The default answer is no, which
cancels `init` without changing anything. `--existing-project` answers yes
without asking. Without a terminal and without `--existing-project`, `init`
fails, and the error suggests the option.

KnapSaC never overwrites or deletes a file that existed before. If
`KnapSaC.toml` exists, `init` fails, because the directory is already a
package. If another file that it would create exists, such as `src/main.sac`,
`init` fails before it writes anything. A directory that already exists, such
as `src/`, is used.

### Failures

If any part fails, such as `git init`, KnapSaC removes only what did not exist
before `init` started: the files and directories that it created, including
missing parents of `--path`. An existing `.gitignore` gets its old contents
back. A `.git` that existed before is kept, also when `git init`
reinitialized it, for example because `git` did not see it as a working tree:
`git init` only adds what is missing there, so KnapSaC cannot tell which of
its files are new, and the repository may hold the user's work. Before `init`
starts, KnapSaC records whether `.git` exists, and removes it after a failure
only if it did not.

## Not chosen

- **Modules and programs found from the directory layout**, as Cargo finds
  `src/lib.rs` and `src/bin/`. Declaring them keeps one way to do it, and a
  default directory such as `src/` would make every program in it a module.
- **Several libraries in one package**, each with its own name, as in Cabal.
  Module names are global in SaC, and a dependency gives all modules of a
  package anyway, so several libraries would only group the files, which
  `dirs` already does.
- **A `version` field**, which could disagree with the tag.
- **Renaming a dependency**, as Cargo's `package = "…"` does.
- **`knapsac new`**, Cargo's command for a new directory. `knapsac init --path`
  does the same.
- **An answer that wipes a directory that is not empty** before the project is
  put there. It would delete the user's files, perhaps a whole Git repository,
  and could not be undone. A user who wants to start again removes the
  contents first.
