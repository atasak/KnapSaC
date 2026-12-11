# The central cache

One cache on the machine holds the source code and the builds of dependencies,
so that every project can reuse them. It can hold several versions of each
package, and several builds of each version. Everything in it can be made again,
by downloading or building, so removing an entry or the whole cache never loses
work.

## Location

| Platform | Default |
|---|---|
| Linux | `$XDG_CACHE_HOME/knapsac`, or `~/.cache/knapsac` if `XDG_CACHE_HOME` is not set or not absolute |
| macOS | `~/Library/Caches/knapsac` |

- **The environment variable `KNAPSAC_HOME`** gives another location. It must be
  an absolute path.
- **The library takes the location from its caller.** Only the program looks at
  `KNAPSAC_HOME` and the defaults, so that tests always pass a temporary
  directory (see [restricted file access](file-access.md)).
- **The path must not contain whitespace or any of the characters**
  `` " ' ` \ $ ; & | < > ( ) * ? [ ] { } ! # ~ ``. KnapSaC refuses such a path
  with an error that names the character and suggests `KNAPSAC_HOME`. `sac2c`
  passes the directories of module libraries to the linker as
  `-L<dir> -Wl,-rpath,<dir>` without quotes (`AddModLibPath` in
  `modules/cctools.c`, see [the SaC compiler](sac-compiler-integration.md#how-sac2c-links)),
  so such a path would break linking.
- **KnapSaC creates the cache when it first needs it**, with any missing parent
  directories, but only in a directory that may become a cache (see
  [below](#only-a-cache-is-used)).

### Only a cache is used

A mistaken location, such as `KNAPSAC_HOME=$HOME`, must never make KnapSaC
write into the user's files, or let
[`knapsac cache clean`](#removing-entries) remove `~/tmp`, the files in
`~/locks/` or directories in `~/src/`. So **only a directory with the file
`version` is a cache.** The location is one of these:

| The location | Every command that uses the cache | `knapsac cache list` and `clean` |
|---|---|---|
| A directory with `version` | uses it; another format in `version` is [an error](#layout) | use it; another format in `version` is an error |
| Missing, or a directory that may become a cache | creates the cache | treat it as an empty cache, and create nothing |
| Any other directory | stops with the error below | stop with the error below |

- **A directory may become a cache** if it is empty, or holds only what
  creating a cache makes before `version` exists: `cache.lock`, `locks/`
  with only `version.lock`, and `tmp/` with only `version`. These are there
  while another process creates the cache, or after it was interrupted. So a
  directory that the user made for `KNAPSAC_HOME` before the first run is
  fine.
- **KnapSaC looks before it creates anything**, also `cache.lock`. A
  directory that may become a cache is not locked by `knapsac cache list` and
  `clean`: there is nothing in it to list or remove.
- **The error** names the location, and creates and removes nothing:

  ```text
  error: /home/me is not a KnapSaC cache: it has no file `version` and holds other files; set KNAPSAC_HOME to a new or empty directory
  ```

Treating such a directory as an empty cache in `knapsac cache list` and
`clean` was not chosen: `list` would show `Total: 0 entries` for the wrong
directory, and hide the mistake that every other command reports.

## Layout

```text
<cache>/
├── version                              the format of the cache: 1
├── cache.lock                           held by every command that uses the cache
├── src/<repo-key>/<commit>/             the files of a repository at one commit
├── src/<repo-key>/<commit>.used         when a command last used it
├── manifest/<repo-key>/<commit>/        the KnapSaC.toml files of a repository at one commit
├── scan/<package-key>/<commit>/<scan-key>.toml   the modules, objects and libraries that each module of a package uses
├── build/<package-key>/<module>/<build-key>/   one build of one module
├── build/<package-key>/<module>/<build-key>.compiled   when something that needs it was last built
├── build/<package-key>/<module>/<build-key>.ran        when knapsac run last ran a program that uses it
├── script/<package-key>/<commit>/<identity>/   the output of a package's build script
├── script/<package-key>/<commit>/<identity>.compiled   when something that needs it was last built
├── script/<package-key>/<commit>/<identity>.ran        when knapsac run last ran a program that uses it
├── index/index.toml, url, etag          the copy of the package index
├── locks/<entry>.lock                   one lock per entry
└── tmp/<entry>, <entry>.git, <entry>.cwd   an entry while it is being made
```

`<entry>` is the path of an entry relative to the cache, such as
`src/numerics-3f9a0c1d2b4e5f60/3147391d946bb4b6c68edd901f2add6ac1f31f8c`.

- **`version`** holds the format of the layout. If it holds another number,
  KnapSaC stops with an error that says that another version of KnapSaC made the
  cache, and that removing it is safe. Until the first release, the format can
  change without converting older caches (see
  [unplanned work](../dev/unplanned-work.md#before-the-first-release)).
- **A source entry**, `src/<repo-key>/<commit>/`, holds all files of a
  repository at one commit, without `.git`. It is stored by commit, not by tag,
  so that all packages in one repository share it, and a moved tag never changes
  an existing entry. A package's source code is
  `src/<repo-key>/<commit>/<dir>/`, where `<dir>` is the package's directory
  at that commit (see [the configuration file](configuration-file.md#packages)).
  **A source entry is read-only:** KnapSaC removes the write permission of
  every file and directory in it, for the owner, the group and others, when it
  makes the entry (see [making an entry](#making-an-entry)). A
  [build script](building-and-running.md#build-scripts) that writes into its
  package then fails at once, instead of racing with the same script of
  another target. Removing the entry therefore needs write permission on its
  directories first, which KnapSaC gives back when it
  [removes entries](#removing-entries). A plain `rm -rf` of the cache fails
  on them, as for Go's module cache: use `knapsac cache clean --all`, or
  `chmod -R u+w` first.
- **A manifest entry**, `manifest/<repo-key>/<commit>/`, holds only the
  `KnapSaC.toml` files of a repository at one commit, which
  [choosing versions](versions-and-lock-file.md#choosing-versions) needs (see
  [below](#reading-the-configuration-of-a-version)).
- **A scan entry**, `scan/<package-key>/<commit>/<scan-key>.toml`, is a file
  with the modules that each module of a package uses, the objects of
  `linkobj` that it links and its libraries of `linkwith`, according to
  `sac2c -M`
  (see [the module graph](building-and-running.md#the-module-graph)).
  `<scan-key>` is the first 16 hexadecimal digits of the SHA-256 of the
  [build identity](building-and-running.md#build-keys), the macros of the
  package's [features](configuration-file.md#features) and its
  [preprocessor include directories](configuration-file.md#preprocessor-include-directories),
  because the result depends on the target, the options, `sac2c`, `-D` and
  `-cppI`. It is made like the other
  entries, but as a file: in `tmp/<entry>`, and then renamed.
- **A build entry**, `build/<package-key>/<module>/<build-key>/`, holds one
  build of one module: its tree, its module library and a `build.toml` that
  records what it was built from. `<build-key>` is described in
  [building and running](building-and-running.md#build-keys). Only modules that
  are needed are built. Path dependencies, and modules that use their modules,
  are not in the cache; they are built in the project's `target/` (see
  [where a module is built](building-and-running.md#where-a-module-is-built)).
- **A script entry**, `script/<package-key>/<commit>/<identity>/`, holds the
  output of a package's
  [build script](building-and-running.md#build-scripts) for one build
  identity, such as objects, headers and
  [libraries](building-and-running.md#libraries). `<identity>` is the first
  16 hexadecimal digits of the SHA-256 of the build identity.
- **Use is recorded** for the commands that
  [remove entries](#removing-entries), with empty files next to each entry.
  KnapSaC sets a file's time of change to record a use, and creates the files
  together with the entry. They are outside the entry, so that using an entry
  never changes its contents.

  | File | Set when |
  |---|---|
  | `src/…/<commit>.used` | a command uses this source code: to read a `KnapSaC.toml`, to check for [module clashes](versions-and-lock-file.md#a-module-in-two-packages), or to scan or build its modules, also when every module is already built |
  | `build/…/<build-key>.compiled` | a project that needs this module is built, also when it is up to date and nothing is compiled |
  | `build/…/<build-key>.ran` | `knapsac run` runs a program that uses this module |
  | `script/…/<identity>.compiled` | a project that needs a module or executable of this package is built, also when nothing is compiled |
  | `script/…/<identity>.ran` | `knapsac run` runs a program that uses a module of this package |

  Manifest entries and scan entries are small, and record no use.

  A program that is run directly, without `knapsac run`, does not tell KnapSaC.
  For these, the commands that remove entries also read the **time of last
  access of the module libraries** in a build entry, and of the shared
  libraries of a script entry, which the system's loader reads when a program
  starts. These are the regular files named `lib*.so*` or `lib*.dylib` that
  the top level of the script entry reaches: directly in it, or through a
  symbolic link directly in it, such as `libfftw.so -> libfftw.so.3`, because
  the loader reads the file that the link points to, and a link has no time
  of last access of its own. On Linux, the default `relatime` updates it at
  most once a day, and `noatime` not at all. On macOS, APFS updates it each
  time a program loads the library, also when it was updated a moment before.
  This was checked on macOS 15.7.9 (build 24G830, APFS, the volume that holds
  `~/Library/Caches`) with `dev/experiments/13I11-macos-last-access.sh`, which
  starts a program linked through an rpath, as `sac2c` links, and also loads
  the library with `dlopen`; its output is next to it. Only reading the
  library, such as with `cat`, does not update it there, unless the time of
  last access is older than the last change. Where the system does not record
  it, an entry only looks older than it is, and is built again when it is
  needed.
- **`index/`** holds the copy of [the package index](package-index.md#downloading-it)
  with the URL that it came from and its `ETag`. Unlike an entry, the copy is
  replaced when the index changes, under the lock `locks/index.lock`.

### URLs

URLs come from the `KnapSaC.toml` of every dependency, from the
[package index](package-index.md) and from `KnapSaC.lock`, which can change in a
pull request. KnapSaC checks each URL before it uses it, wherever it comes from,
in this order:

1. **A URL that starts with `-` is refused**, so that `git` can never read it
   as an option.
2. **`<transport>::<address>` is refused**, such as `ext::sh -c …`. For this
   form, `git` runs a helper program.
3. **`<scheme>://…` is allowed** only for `https`, `ssh`, `git` and `file`.
4. **A URL with a `:` before its first `/` is scp-like**: `[<user>@]<host>:<path>`,
   as in `git@github.com:sac/fft.git`. The host consists of letters, digits,
   `.` and `-`, or is an IPv6 address in `[…]`. Neither the user nor the host
   may start with `-`, because `git` passes them to `ssh`.
5. **Anything else is a path**, which must be absolute. A relative path would
   depend on the directory that KnapSaC runs in, and means nothing in the
   `KnapSaC.toml` of a downloaded package.

A refused URL is an error that names the URL, where it came from, and the
reason. Without the feature `real-directories`, only paths and `file://` URLs
inside a test directory are allowed (see
[restricted file access](file-access.md#git)).

### Keys

- **The normalized URL** of a repository is its URL with the scheme and host in
  lowercase, and without a trailing `/` or `.git`. So
  `https://GitLab.com/sac/numerics.git/` and `https://gitlab.com/sac/numerics`
  are the same repository. An scp-like URL keeps its form, with the host in
  lowercase and without a trailing `/` or `.git`: `git@GitHub.com:sac/fft.git`
  becomes `git@github.com:sac/fft`. A path is not resolved, so it keeps its
  symbolic links and its case. Other differences, such as `https` and `ssh`
  URLs of one repository, give different keys. An scp-like URL is not
  converted to `ssh://`, because its path is relative to the home directory on
  the remote, and the path of an `ssh://` URL is absolute.
- **`<repo-key>`** is the last part of the normalized URL's path (for an
  scp-like URL, of the part after the `:`), followed by `-`
  and the first 16 hexadecimal digits of the SHA-256 of the normalized URL. In
  the readable part, letters become lowercase, and characters other than
  letters, digits, `-` and `_` become `_`. Example:
  `numerics-3f9a0c1d2b4e5f60`.
- **`<package-key>`** is the package's name, followed by `-` and the first 16
  hexadecimal digits of the SHA-256 of the normalized URL. A package from the
  [index](package-index.md) and a Git dependency on the same repository have
  the same key. The package's directory is not part of the key, because it can
  change between versions.
- **`<commit>`** is the full hexadecimal name of the commit: 40 digits, or 64
  for a repository that uses SHA-256.

The name of a package, a module or a target is checked before it is used in a
path: see [the configuration file](configuration-file.md#general-rules),
[`[library]`](configuration-file.md#library) and
[targets](building-and-running.md#targets). A commit and a package's `dir` from
the lock file are checked when it is read (see
[versions](versions-and-lock-file.md#checks-when-it-is-read)).

## Using the cache at the same time

Several KnapSaC processes can use the cache at the same time, for example two
projects that are built at once. They are kept apart by locks on files, with
`File::lock` and `File::lock_shared` from Rust's standard library.

- **A command that cannot get a lock waits for it, and never fails because of
  it.** When it has to wait, it prints once what it waits for, such as
  `Waiting for another KnapSaC process that downloads numerics 3147391d…`. It
  waits without a time limit; the user can stop it with Ctrl-C.
- **Every command that uses the cache holds a shared lock on `cache.lock`** for
  as long as it runs. The commands that [remove entries](#removing-entries) take
  an exclusive lock instead, so that they never remove an entry that another
  process uses. A program that `knapsac run` started is not such a process:
  `knapsac run` releases `cache.lock` before the program starts (see
  [the project lock](building-and-running.md#the-project-lock)).
- **Each entry has its own lock**, `locks/<entry>.lock`, which the process that
  makes the entry holds. Removing a lock file while another process waits for
  it would let two processes make the same entry. So only
  [`knapsac cache clean`](#removing-entries) removes them: it holds the
  exclusive lock on `cache.lock`, and every process that takes an entry's lock
  holds the shared one, so no process can hold or wait for a lock file then.
- **The locks only work on a local file system.** On a network file system such
  as NFS, locks may not work. The cache is then not safe for processes on
  several machines at once.

### Making an entry

An entry is only visible when it is complete:

1. If the entry exists, use it.
2. Take the entry's lock, and wait if needed.
3. If the entry exists now, another process made it. Release the lock and use
   it.
4. Remove `tmp/<entry>`, `tmp/<entry>.git` and `tmp/<entry>.cwd`, each if it
   exists. Any of them is left by a process that was interrupted while it made
   the entry.
5. Download or build into `tmp/<entry>`, with the help of `tmp/<entry>.git`
   for a download, and `tmp/<entry>.cwd` as the
   [working directory of `sac2c`](building-and-running.md#the-working-directory).
6. Remove `tmp/<entry>.git` and `tmp/<entry>.cwd`. For a source entry, remove
   the write permission of everything in `tmp/<entry>` except the directory
   itself. Rename `tmp/<entry>` to the entry. For a source entry, then remove
   the write permission of its directory too. Release the lock.

`tmp/` is inside the cache, so the rename is on one file system and is atomic.
`tmp/<entry>` is a directory, except for a scan entry, which is a file.

- **The directory of a source entry stays writable until the rename,**
  because on Linux, moving a directory into another one needs write
  permission on the directory that moves, to change its `..`. A process that
  finds the entry in step 1 in that moment could still write directly in its
  directory. This is accepted: the read-only entry catches a build script's
  mistake, and is not a protection against attacks, and such a script fails
  on every later build.
- **Removing a path in `tmp/`,** in step 4, after a failure and in
  [`knapsac cache clean`](#removing-entries), first gives the owner write
  permission on each directory in it, without following symbolic links, and
  then deletes it, because a leftover may be a read-only source entry.

- **If a download or build fails**, KnapSaC removes the three paths of step 4,
  releases the lock and reports the error. No entry is left behind.
- **If KnapSaC is interrupted or killed**, the paths stay. The system releases
  the lock, and step 4 removes them the next time.

## Talking to Git

KnapSaC **runs the `git` program**. If `git` is not installed, KnapSaC stops with
an error that says that it needs `git`. When a `git` command fails, the error
contains what `git` wrote.

**Git 2.24 or newer is needed**, because older versions do not know
`--end-of-options`. Before its first other call of `git`, a command runs
`git --version` once. An older version, or output that does not start with
`git version <major>.<minor>`, stops the command with an error that shows it:

```text
error: KnapSaC needs Git 2.24 or newer, but `git --version` gives: git version 2.20.1
```

Suffixes such as `2.39.3 (Apple Git-146)` and `2.45.1.windows.1` are accepted.

- **Every command gets an explicit `--git-dir`**, so that `git` never looks for a
  repository in a parent directory.
- **The variables that point `git` at a repository are removed**, such as
  `GIT_DIR` and `GIT_WORK_TREE`, which a Git hook or a shell may have set.
  KnapSaC always names the repository itself, so these would only make `git`
  use another repository, for example in [`knapsac init`](configuration-file.md#git).
- **`--end-of-options` comes before every URL**, and before the other values
  that come from outside, such as a tag, so that `git` never reads them as
  options. Each URL is also [checked](#urls) before `git` runs.
- **Without a terminal**, `GIT_TERMINAL_PROMPT=0` makes `git` fail instead of
  asking for a password.
- **The user's Git configuration is used**, so that credentials, SSH settings,
  proxies and `insteadOf` work as they do for the user. KnapSaC overrides the
  settings that would change the downloaded files:
  `-c core.autocrlf=false -c core.eol=lf -c submodule.recurse=false`, and
  `GIT_LFS_SKIP_SMUDGE=1`.
- **Without the feature `real-directories`, the user's configuration is left
  out**, and remotes must be local; see [restricted file access](file-access.md#git).

### Listing the versions of a package

```text
git ls-remote --tags --end-of-options <url>
```

This asks the remote for its tags without downloading anything. Each line is a
commit and a tag. An annotated tag appears twice: once as `refs/tags/<tag>`, with
the tag object, and once as `refs/tags/<tag>^{}`, with the commit that it points
to. A lightweight tag appears once, with its commit. KnapSaC takes the commit
from the line with `^{}` if there is one. The result is each tag with its
commit. Which tags are versions is decided in
[versions and the lock file](versions-and-lock-file.md#versions-are-tags).

### Downloading a version

To make `src/<repo-key>/<commit>/` for a tag that should point to `<commit>`,
with `<g>` = `tmp/<entry>.git` and `<t>` = `tmp/<entry>`:

```text
git init --bare --quiet <g>
git --git-dir=<g> fetch --depth 1 --no-tags --quiet --end-of-options <url> refs/tags/<tag>
git --git-dir=<g> rev-parse FETCH_HEAD^{commit}
git --git-dir=<g> --work-tree=<t> checkout --force --quiet <commit> -- .
```

1. Create an empty bare repository, which is removed afterwards.
2. Fetch only the tag, with only the commit that it points to and no history.
3. Check that the commit is `<commit>`. If not, the tag has
   [moved](#a-moved-tag).
4. Write the commit's files to `<t>`.

KnapSaC then removes `<g>`, and renames `<t>` to the entry. Submodules and files
in Git LFS are not downloaded (see
[unplanned work](../dev/unplanned-work.md#later-features)).

For a [dependency on a branch or a commit](versions-and-lock-file.md#dependencies-on-a-branch-or-a-commit),
KnapSaC fetches the commit itself instead of `refs/tags/<tag>`. For a branch,
it first asks for the branch's commit with `git ls-remote --end-of-options <url> refs/heads/<branch>`,
when it [chooses versions](versions-and-lock-file.md#choosing-versions).

**Checked with GitHub and GitLab**, with Git 2.56.1: `git ls-remote --tags`, a
fetch of one tag with `--depth 1`, and a fetch of one commit with `--depth 1`
work on `github.com/BurntSushi/ripgrep` (tag `14.1.0`, 610 KiB) and
`gitlab.com/libeigen/eigen` (tag `3.4.0`, 3.1 MiB). Annotated tags gave a line
with `^{}`. Fetching a commit instead of a tag also works on both.

### Reading the configuration of a version

To choose versions, KnapSaC needs the `KnapSaC.toml` files of each version that
it tries, but not the rest of the source code. It makes a manifest entry,
`manifest/<repo-key>/<commit>/`, by fetching the commit without the contents of
its files, and then only the files that it needs. The entry is made like every
other entry, through `tmp/`, with `<g>` = `tmp/<entry>.git`:

```text
git init --bare --quiet <g>
git --git-dir=<g> config core.repositoryformatversion 1
git --git-dir=<g> config extensions.partialClone origin
git --git-dir=<g> config --end-of-options remote.origin.url <url>
git --git-dir=<g> config remote.origin.promisor true
git --git-dir=<g> config remote.origin.partialclonefilter blob:none
git --git-dir=<g> fetch --depth 1 --filter=blob:none --no-tags --quiet --end-of-options origin refs/tags/<tag>
git --git-dir=<g> rev-parse FETCH_HEAD^{commit}
git --git-dir=<g> ls-tree --end-of-options <commit> -- KnapSaC.toml
git --git-dir=<g> cat-file -p <commit>:KnapSaC.toml
git --git-dir=<g> ls-tree --end-of-options <commit> -- libs
git --git-dir=<g> ls-tree --end-of-options <commit> -- libs/blas
git --git-dir=<g> ls-tree --end-of-options <commit> -- libs/blas/KnapSaC.toml
git --git-dir=<g> cat-file -p <commit>:libs/blas/KnapSaC.toml
```

1. Create an empty bare repository that may fetch missing contents from the
   remote later. The settings must be stored in the repository, not given with
   `-c`, because each later `git` command needs them.
2. Fetch the commit and its directories, but not the contents of its files.
3. Check the commit, as for a source entry.
4. Ask the commit's tree whether the root `KnapSaC.toml` exists, and read it if
   it does. The tree is already local after the fetch, and Git fetches the
   file's contents when it is read.
5. Do the same for the `KnapSaC.toml` of every package that its
   [`[packages]`](configuration-file.md#packages) lists, here a package in
   `libs/blas`. KnapSaC asks for each part of the path with its own call,
   because `git ls-tree` lists nothing for a path through a symbolic link, so
   a link in a directory on the way would look like a missing file. It stops
   at the first part that is missing, and gives an error at the first part
   that is not what it must be.

The entry holds these files at their paths in the repository, so
`manifest/<repo-key>/<commit>/KnapSaC.toml` and
`manifest/<repo-key>/<commit>/<dir>/KnapSaC.toml`.

- **Whether a file exists is decided only from the tree.** A file that the tree
  does not list is not an error here: it means that the package is not in that
  commit.
- **Each part on the way must be a directory** (`040000 tree`), and the
  `KnapSaC.toml` a file (`100644` or `100755 blob`). A symbolic link
  (`120000`), or another type such as a submodule (`160000`) or a file on the
  way, is an error, and no entry is made (see
  [below](#symbolic-links-in-downloaded-code)). So a manifest entry only
  ever holds files that exist and were read, and reading it again gives the
  same result as making it.
- **A file that the tree lists must be read.** If reading it fails, for
  example because the network is gone when Git fetches its contents, that is an
  error, and no entry is made. A failure is therefore never stored as a missing
  `KnapSaC.toml`, which would make a version look as if it had no package.
- **If the source entry for the commit already exists**, KnapSaC reads the
  files there instead, with the same rules: a file that is there and cannot be
  read is an error.

**Checked with GitHub and GitLab**, with the same repositories and tags as
above: the fetch without contents gets only the commit and its directories
(10 KiB for ripgrep and 61 KiB for Eigen), and reading one file then fetches
only that file.

### Symbolic links in downloaded code

A repository can contain symbolic links, and `checkout` writes them into the
source entry. A link could make a package's directory or its `KnapSaC.toml`
point outside the entry. KnapSaC does not allow them there: **a symbolic link
on the way to a `KnapSaC.toml` that KnapSaC reads is an error**, also a link
in a directory on the way, such as `libs` for `libs/blas`. So is a part of
the path of another type, such as a submodule. The error names the
repository, the tag or commit, and the path of the part:

```text
error: libs in https://gitlab.com/sac/numerics.git at blas-v1.4.0 (3147391d) is a symbolic link; KnapSaC does not allow them on the way to a KnapSaC.toml
```

This is the same for a release and for a dependency on a branch or a commit.
A release is not skipped, unlike a
[broken release](versions-and-lock-file.md#versions-are-tags), so the command
stops even if an older version would do. Such a repository is not supported,
and an error is simpler than recording the link in the manifest entry.

In a manifest entry, KnapSaC finds the link with `git ls-tree`, one call for
each part of the path (see [above](#reading-the-configuration-of-a-version)).
When it reads the files from a source entry instead, it looks at each part of
the path without following links, and gives the same error. There, a
submodule is an empty directory, because `checkout` writes one for it, and Git
stores no empty directories otherwise, so an empty directory on the way counts
as a submodule. Inside a package, the rules for
[the library](configuration-file.md#library) and
[fingerprints](building-and-running.md#fingerprints-what-changed-in-target)
apply.

### A moved tag

A tag can be moved to another commit after a version was recorded in the lock
file. KnapSaC notices this whenever it contacts the remote:

- when it lists the tags, and the commit of a locked tag is not the one in the
  lock file;
- when it downloads a version, and the fetched commit differs, for example
  because the tag moved between listing and fetching.

It then stops with an error that names the repository, the tag, the commit in
the lock file and the commit that the tag now points to. It never uses the other
commit by itself. The error suggests `knapsac update <name>`, which accepts
the new commit (see
[versions and the lock file](versions-and-lock-file.md#a-moved-or-missing-tag)).

If the entry for the locked commit is already in the cache, KnapSaC uses it and
does not contact the remote, so a build also works without the network.

## Everything that is missing is made again

`knapsac build` and `knapsac run` make sure that every source entry, build
entry and script entry that the project needs exists, and download, build or
run what is missing (see [building and running](building-and-running.md)). A
script entry is needed whenever a module or executable that the build needs
uses its package's modules, also when they are all built (see
[when a build script runs](building-and-running.md#when-it-runs)), so a
removed script entry is made again even when the package's build entries are
kept. So removing entries, or the whole cache, is always safe for KnapSaC.

A program that was built earlier finds its module libraries in build entries
through the `rpath` (see
[the SaC compiler](sac-compiler-integration.md#how-sac2c-links)). If such an entry
was removed, the program does not start when it is run directly, until
`knapsac build` or `knapsac run` builds it again. KnapSaC does not copy the
libraries into `target/` (see
[running programs](building-and-running.md#running-programs)).

## Removing entries

KnapSaC never removes entries by itself, except the leftovers in `tmp/`.
[`knapsac cache list`](command-line-interface.md#knapsac-cache-list) shows the
entries with their last use, and
[`knapsac cache clean`](command-line-interface.md#knapsac-cache-clean) removes
them. They:

- only use a directory that is a cache, and create nothing in one that may
  become a cache (see [only a cache is used](#only-a-cache-is-used));
- hold the exclusive lock on `cache.lock`, and so wait until no other KnapSaC
  process uses the cache;
- can remove entries that were not used for some time, according to the
  [recorded use](#layout), or all entries. A build entry's last use is the
  latest of `.compiled`, `.ran` and the last access of its module libraries,
  and a script entry's the latest of `.compiled`, `.ran` and the last access
  of its shared libraries;
- first rename an entry into `tmp/`, and only then delete it. An interrupted
  removal therefore never leaves an entry that looks complete. For a source
  entry, they first give its directory write permission back, which the
  rename needs, and before deleting, all its directories (see
  [making an entry](#making-an-entry));
- remove everything in `tmp/` and the files in `locks/`, which no other process
  can use while they hold the exclusive lock (see
  [using the cache at the same time](#using-the-cache-at-the-same-time)).

## Not chosen

- **A Rust library for Git**, `git2` (libgit2) or `gix` (gitoxide). The `git`
  program uses the user's credential helpers, SSH configuration, proxies and
  `insteadOf` exactly as `git` in a terminal does. `git2` does not, and Cargo
  advises `net.git-fetch-with-cli` for this reason. `gix` supports fewer ways to
  log in. Go, pip and uv also run `git`. SaC developers have `git` anyway, and
  KnapSaC already depends on another program, `sac2c`.
- **A Git repository per package in the cache**, as Cargo's `git/db`. With
  `--depth 1`, it would save little between versions.
- **Source entries stored by tag.** A moved tag would then change an entry that
  builds were made from.
- **One lock for the whole cache.** A long build of one project would block every
  other project.
- **`~/.knapsac` as the default.** Everything in the cache can be made again, so
  it belongs in the system's directory for caches.
