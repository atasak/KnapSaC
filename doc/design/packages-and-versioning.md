# Packages and versioning

This page covers the life of a package, from creation to installation on another
machine. Compilers are not meant to call the package commands; users run them
(thesis §7.2, §10.4). The syntax is in
[Command-line interface](command-line-interface.md#package-commands), and the
stored fields are in [Registry format](registry-format.md#packages).

```text
standalone modules under one directory
    | create     convert them; initialize Git if needed
    v
local package, "not_versioned"
    | publish    set the version, write the manifest, commit, tag
    v
local package with a version
    | upload     set the identifier and URL, commit, push
    v
remote Git repository
    | download   fetch one version, build it, register it
    v
package in its own directory under the KnapSaC root
```

## Identity

§7.1.3 requires a unique package identifier and suggests the remote Git URL. The
examples use something shorter:

- At creation, the maintainer chooses a unique identifier, such as
  `example_pkg_x` (B.9).
- At upload, the identifier is changed to match the Git URL. For
  `https://github.com/jcuppen/pkg_x` it becomes `jcuppen/pkg_x`. The full URL is
  stored separately, as `remote_location` (B.11).

A package module is identified by the package identifier, module identifier and
version. This is enough even when several versions are installed (§7.1.3).
Search results show it as `jcuppen/foo::module_a @ 1.0.0` (B.8).

## Storage

In the registry, the key of a package is its package root.

- **A package created locally** stays where it is. Its root is the directory
  passed to `create` (B.9).
- **A downloaded package** gets a new directory with a random name under the
  KnapSaC root, such as `/path/to/knapsac_root/as66RT` (B.12). Several versions
  can therefore be installed side by side. The Nix store inspired this (§8.1,
  p. 41), but KnapSaC's names are random and not derived from the package's
  contents or dependencies.

Inside the package root, sub-paths and output paths are relative. This example
is based on Figures 46 and 48:

```text
/path/to/knapsac_root/
  JjMPQ/            package root and Git repository
    x/
      x.sac         sub-path "x/x.sac"
      output/       output path "x/output"
```

The manifest is also stored in the package root, but the thesis does not name
the file.

## Versions

- A new package has the version `not_versioned` (B.9). Other versions have the
  form `MAJOR.MINOR.PATCH` (App. A).
- Following a versioning scheme is strongly encouraged but **not enforced**,
  because no scheme can guarantee compatibility (§7.1.3). The
  [rationale](rationale.md#versioning) explains this further.
- A dependency on a package module stores one version, not a range (§7.1.3,
  Fig. 51).
- A dependency must not change without the developer's consent. It would be
  useful to tell developers about newer versions (§6.5.3), but the thesis designs
  no command for this, or for updating.

`publish` increases one part of the version (B.10):

| Argument | Example in the thesis |
|---|---|
| `major` | `0.y.z` → `1.0.0` |
| `minor` | `x.0.z` → `x.1.0` |
| `patch` | `x.y.0` → `x.y.1` |

The examples imply that the parts after the increased one are reset to zero. The
thesis does not state this as a general rule.

## Manifest

KnapSaC keeps three kinds of information apart:

| | Contents | Written by | In Git |
|---|---|---|---|
| Configuration file | The package's information, including its modules. Later also executables, build modes and compiler flags. | People. KnapSaC changes it only when asked, for example to publish a version, and keeps everything else in it. | Yes |
| Lock file | The exact versions and source code of [all package dependencies](dependency-resolution.md#dependencies-of-packages), including their own dependencies | KnapSaC | Yes |
| [Registry](registry-format.md) | What is on this machine, such as absolute paths and installed packages | KnapSaC | No |

**The first two files replace the manifest in the thesis.** There, KnapSaC
generates one file with everything, so it would overwrite what people add to it.
Package dependencies still use exact versions. Phase 5 decides the files' names,
formats and exact contents, and what this changes in the operations below. Until
then, the rest of this page describes the manifest in the thesis.

**A project only needs a configuration file if there is a reason for it.** A
package needs one to be published, and the later build and run commands may need
one too. Calling the compiler directly, with stray or standalone modules, works
without one. A project can have a configuration file without being a package.

In the thesis, the manifest carries the package's information, including its
dependencies, to other machines, where KnapSaC can import it. It plays the same
role as npm's `package.json` (§7.4.3).

`publish` writes everything in the package object to the manifest, in the root of
the package and its repository (B.10). `upload` then adds the remote URL to both
the registry and the manifest (B.11).

## Building modules

The `language` fields give KnapSaC a uniform way to call a compiler (§8.1,
Figs. 47 and 48):

```text
{COMPILER_COMMAND_NAME} {PATH_TO_FILE} {OUTPUT_OPTION} {OUTPUT_DIRECTORY}
```

For example:

```text
sac2c /path/to/knapsac_root/JjMPQ/x/x.sac -o /path/to/knapsac_root/JjMPQ/x/output
```

The concept leaves the choice open between minimal information like this and an
executable build script. Either way, KnapSaC must be able to call it uniformly
for any language (§7.1.3, footnote 26).

## Operations

### Create

`create` turns registered standalone modules into a package (§7.2.1, B.9):

1. It takes an identifier, a package root, a compiler command and an output
   option.
2. It selects standalone modules whose paths start with the package root. They
   must meet the requirements for package modules, including the rule about
   their dependencies.
3. It moves them from `items` to a `not_versioned` package under `packages`.
   Their source paths become sub-paths.
4. It updates other items that depend on them, to keep the registry consistent.
5. It initializes a Git repository in the package root if there is none.

In B.9, the absolute output paths are replaced by relative ones:
`/path/to/output/dir/a` becomes `module_a/output`. The examples suggest the
pattern `{module identifier}/output`, but the thesis states no rule.

### Publish

In the thesis, *publishing*, *versioning* and *tagging* are the same operation.
By publishing, a maintainer declares that the latest commit on the primary
branch is a given version (§7.2.1). Nothing is sent to a remote. `publish`
(B.10):

1. increases the version;
2. saves the package object to the manifest;
3. adds the manifest and all module files to Git and commits them;
4. creates a Git tag with the version.

### Upload

Uploading makes a package public by pushing it to a Git repository. Anyone can
view and clone it, but only maintainers should be able to push (§7.2.1,
footnote 27). In the B.11 example, with `-g`, `upload`:

1. changes the identifier to match the URL;
2. stores the URL in the registry and the manifest;
3. commits the changes and pushes them. With `--force`, it does a forced push.

The thesis notes that its implementation does not update the identifier
correctly (footnote 44).

### Download

`download` takes a Git URL and a SemVer version (§7.2.1, B.12). It:

1. downloads that version into a new directory with a random name under the
   KnapSaC root;
2. builds the package's modules;
3. records the package and its modules in the registry.

Building comes from §7.2.1; B.12 does not mention it. Neither section gives the
exact order, so the numbers above only help to list the steps.

**`download` also gets the package's dependencies**, including their own
dependencies. The thesis does not say this. It uses the exact versions that were
recorded, so it needs no constraint solver. Outside a project, these are the
[defaults](dependency-resolution.md#dependencies-of-packages) in the package's
lock file. A package's dependencies are built before the package itself. If
anything cannot be downloaded or built, the download fails and the requested
package is not registered. A package must therefore also record where its
dependencies can be found.

## Gaps and contradictions

### Identity and versions

- **Identifier.** §7.1.3 suggests the full URL, and §7.3 gives
  `github.com/user/package::A` as an example of how a compiler might refer to a
  module. The registry examples use only `user/package`. This leaves out the
  host, so repositories on different hosts can get the same identifier.
- **Ambiguous commands.** `publish` and `upload` select a package by identifier
  only. The thesis does not say which one they use when several versions share
  that identifier.
- **References after an upload.** The thesis does not say whether existing
  dependencies are updated when the identifier changes.
- **SemVer is not optional in practice.** A scheme is not enforced (§7.1.3), but
  `download` requires a SemVer version (§7.2.1), the grammar allows only three
  numbers or `not_versioned`, and `publish` has only SemVer increments. One
  reading is that the *format* is fixed but its *meaning* is not checked. The
  thesis does not say so.
- **First version.** The thesis does not say how to increment `not_versioned`.
  B.10 runs `publish` with `major` but does not show the result. B.12 downloads
  version `1.0.0` of a similar package, which suggests a starting point of
  `0.0.0`.

### Git and the manifest

- **The tag may miss the final manifest.** `publish` creates the tag *before*
  `upload` changes the identifier and URL in a new commit. The thesis does not
  say whether the tag is moved, or even pushed. If `download` uses the original
  tag, it gets a manifest without those changes. The B.12 result does include
  them.
- **Manifest format.** The file name, format and exact fields are not given. It
  is unclear whether the manifest contains the package root, which differs per
  machine. There is also no
  [format for a package module's dependencies](registry-format.md#gaps-and-contradictions).
- **Contents of the commit.** §7.2.1 mentions only a manifest update, while B.10
  also commits all module files. Neither covers other files needed for a build,
  existing staged changes, or a branch other than the primary one.
- **Git details.** The tag format, existing tags, a missing or different remote,
  `upload` without `-g`, and authentication are not covered.

### Creating, downloading and building

- **What `create` selects.** §7.2.1 speaks of "standalone packages" where the
  context calls for standalone *modules*. The thesis does not say whether every
  matching module is included, what happens to executables or modules that do
  not qualify, or how to handle duplicate identifiers. The `modules` map cannot
  hold duplicates.
- **References to an unversioned package.** `create` must update dependent
  items, but a package dependency needs a version. The thesis does not say what
  to store for a `not_versioned` package, or what happens to the reference when
  the package is published.
- **Dependencies within a package.** A dependency includes a version. The thesis
  does not say how modules in one package refer to each other, or whether these
  versions change on each publish.
- **Artifacts after `create`.** The thesis does not say whether `create` rebuilds
  the modules or moves their artifacts to the new output location.
- **Dependencies of a downloaded package.** There is no format yet for where they
  can be found. The `Package` entry contains no URL, and an identifier such as
  `user/package` does not include the host. It is also not decided how to handle
  cycles and packages that are already installed, whether dependencies that were
  installed successfully stay if the download fails, or in what order the modules
  within one package are built.
- **Failures.** Downloading the same version twice, a missing tag or manifest, a
  failed build, and cleanup after errors are not covered.
- **Build limits.** The build format has no place for extra arguments, compiler
  versions, build dependencies or several output options. The thesis does not
  say how the compiler gets dependency paths during this build. Presumably it
  asks KnapSaC, as in [compiler integration](compiler-integration.md).
- **Removing packages.** The concept allows any recorded information to be
  removed (§7.2.1). The `remove` command does not support packages or package
  modules (B.4, §13.3.2).
- **Location of the KnapSaC root.** The thesis gives only placeholders:
  `/path/to/knapsac_root`, and once `/home/knapsac_root` (B.12).
