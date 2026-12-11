# Restricted file access

KnapSaC writes to the central cache, to projects and to Git repositories, and a
mistake in a test could change real files there. So by default KnapSaC can only
use files in **test directories**: temporary directories that are given
explicitly. A Cargo feature turns this off for real use.

## The feature `real-directories`

- **Without the feature, access is restricted.** This is the default, also in
  release builds. A build for users is made with
  `cargo build --release --features real-directories`, or the same with
  `cargo install`.
- **The feature cannot be combined with `test`, `doctest` or
  `debug_assertions`.** Compilation then fails with `compile_error!`, so no
  test and no development build can use real directories by accident.
- **This does not cover integration tests in release mode**, which have none of
  the three. Test commands therefore never turn the feature on, and the
  [checks](../dev/procedures/all-checks.md) do not either.
- **Without the feature, every call of the program first prints a line** on
  standard error that says so, before anything else, also for `--help`,
  `--version` and the error about a missing `KNAPSAC_TEST_DIR`:

  ```text
  warning: this KnapSaC is built without `real-directories` and only uses files in KNAPSAC_TEST_DIR; see doc/design/file-access.md in KnapSaC's repository
  ```

  It is a warning, so `--quiet` does not hide it. Someone who built KnapSaC
  without the feature then knows at once why it refuses their files.
- **With the feature, there are no checks at all**, and nothing on this page
  applies.

## The test directories

Without the feature, KnapSaC holds a **set of test directories** for the whole
process. Every file that it reads, writes, creates or removes must be inside one
of them.

- **The program** takes one directory from the environment variable
  `KNAPSAC_TEST_DIR` when it starts, and adds it to the set. Without the
  variable, it stops with an error that says that this build only works in a
  test directory, and that a build for real use needs `real-directories`.
  It does this before it reads the command line, so that no command line
  reaches the library without a test directory. Without the variable, also
  `--help` and a wrong command line give this error, with exit code 1 instead
  of the usual 2 (see [exit codes](command-line-interface.md#exit-codes)).
- **Tests** add the directory of each `TestDir` when it is created, and remove
  it when it is dropped. `TestDir` is in the library's module
  `knapsac::testing`, which only exists without the feature, so it reaches the
  set directly. Unit tests, documentation tests and the tests of the program in
  `tests/` can all use it (see the
  [conventions](../dev/conventions.md#the-crate)). `cargo test` runs many tests at once in one process,
  each with its own directory, so the set can hold several. One test could
  therefore use another test's directory, but every directory in the set is
  temporary, so no real file is touched.
- **A directory is only added if** it is absolute and exists, it is inside the
  system's temporary directory (`std::env::temp_dir`), and no Git repository
  contains it. Otherwise, the program stops, or the test panics.
    - The temporary directory is `TMPDIR` when that is set. It is refused if it
      is `/`, relative, or the home directory or one of its parents, so that a
      wrong `TMPDIR` cannot make real directories count as temporary.
    - A repository is found by looking for `.git`, a directory or a file, in
      the directory and each parent, without running `git`. A bare repository
      above the directory is not noticed.
- **The set is global** rather than passed to each function, so that the code
  for real use and for tests is the same. Threads that KnapSaC starts, such as
  the [parallel calls of `sac2c`](building-and-running.md#in-parallel), use the
  same set.
- **The defaults move into the directory.** The program uses
  `<dir>/cache` as the [central cache](central-cache.md#location) and
  `<dir>/settings.toml` as the
  [settings file](building-and-running.md#the-settings-file), unless
  `KNAPSAC_HOME` or `KNAPSAC_SETTINGS` gives another location. The
  [package index](package-index.md#its-location) has no default: a command
  that needs it requires `KNAPSAC_INDEX`, as a file inside a test directory.

## The checks

Before each operation on files, KnapSaC checks every path that it uses:

- **The path is resolved first**: `..` and symbolic links are followed, and for
  a file or directory that does not exist yet, its nearest existing parent is
  resolved. The result must be inside a test directory.
- **A path outside is refused, never redirected**, with an error that names the
  path. The check comes before the operation, so a refused operation changes
  nothing.
- **This also applies to paths that KnapSaC searches**, such as the parents of
  the current directory when it [finds the project](command-line-interface.md#finding-the-project).
  The search stops at the test directory.
- **Paths from the environment**, `KNAPSAC_HOME`, `KNAPSAC_SETTINGS` and
  `KNAPSAC_INDEX`, are checked in the same way when they are used.
- **The checks protect against mistakes, not attacks.** A file that is replaced
  by a symbolic link between the check and the operation is not noticed. Tests
  do not do this.

### Reading outside the test directories

Building needs to look at a few places outside the test directories. KnapSaC
only reads there, and these are the only exceptions to the checks:

- **Looking up `sac2c`.** For a name without `/`, KnapSaC looks in each
  directory of `PATH` for a file with that name that can be run (see
  [finding `sac2c`](building-and-running.md#finding-sac2c)). For a path, it
  checks that the path is such a file. It reads only what the file system says
  about the file, not its contents.
- **Listing the trees that `sac2c` finds.** For the
  [check of module names](versions-and-lock-file.md#a-module-that-sac2c-finds-itself)
  and the [build identity](building-and-running.md#build-keys), KnapSaC lists
  the directories that `sac2c -C` gives and those of `SAC_TREE_PATH`, with
  their subdirectories `tree/<TARGET_ENV>/<SBI>/`, and reads the name, size and
  time of change of each tree, not its contents.
- **Listing `sac2c`'s include directories.** For the check of
  [headers that hide `sac2c`'s](building-and-running.md#c-files), KnapSaC
  lists the names of the files directly in the directories of the `-I` flags
  in `SACINCLUDES` of `sac2c -prsc`, not their contents.

Nothing else outside is read, and nothing there is written, created or
removed. The exceptions have their own functions, which cannot write, so no
other operation gets them by accident. Tests that use a stand-in for `sac2c`
give it trees in their test directory.

## Git

KnapSaC [runs the `git` program](central-cache.md#talking-to-git). Without the
feature:

- **Remotes must be local.** A URL is only used if it is a path or a `file://`
  URL inside a test directory. Others, such as `https` and `ssh`, are refused
  before `git` runs, so tests never use the network.
- **The user's Git configuration is left out**, with `GIT_CONFIG_NOSYSTEM=1` and
  `GIT_CONFIG_GLOBAL=/dev/null`. Settings such as `insteadOf` could otherwise turn
  a local URL into another one. `-c protocol.allow=never -c
  protocol.file.allow=always` also stops any other protocol in `git` itself.
- **`git` does not search above the test directory.** Most commands get an
  explicit `--git-dir`. Where `git` searches for a repository, which is in
  [`knapsac init`](configuration-file.md#git), KnapSaC sets
  `GIT_CEILING_DIRECTORIES` to the test directory, and checks the root that
  `git rev-parse --show-toplevel` finds: it must be inside the test directory,
  or there must be none.

## The network

Without the feature, KnapSaC never uses the network. The
[package index](package-index.md#its-location) is a file inside a test
directory, given by `KNAPSAC_INDEX`, and a URL there is an error. The HTTPS
client is compiled, but refuses to run. Library tests replace it with a fake
from `knapsac::testing`. Git remotes are local, as described above.

## `sac2c` and the programs that are run

`sac2c`, [build scripts](building-and-running.md#build-scripts) and the
programs that `knapsac run` starts use files without these checks. KnapSaC
does not restrict them, but:

- **checks every path that it gives `sac2c`**: the source file, the working
  directory, `-o`, `-T`, `-L`, the directories of `-cppI`, `-Xp -I` and `-E`,
  and the C file and the `-o` of each call with `-cc ccmod` or `-cc ccprog`. It also
  checks the source and the destination of each object that it
  [copies from a build script's output](building-and-running.md#what-a-build-script-makes). For
  [`knapsac debug`](building-and-running.md#knapsac-debug), which passes the
  user's options, it checks the paths of `-o` and `-olib`. `-install` is
  [never accepted](sac2c-options.md#classes-of-options), also with the
  feature;
- **checks every path that it gives a build script**: the script, its working
  directory, `KNAPSAC_OUT_DIR` and `KNAPSAC_PACKAGE_DIR`;
- **runs each call in a directory inside the test directory**, as for every
  call (see [the working directory](building-and-running.md#the-working-directory)),
  and runs programs in the current directory, which is inside it too: KnapSaC
  [finds the project](command-line-interface.md#finding-the-project) in the
  current directory or one of its parents, and that search stops at the test
  directory.

What is not checked:

- **`sac2c` reads `sac2crc` and the standard library**, which are outside the
  test directory. It only reads them.
- **`sac2c` writes temporary files** in the `TMPDIR` of
  [`sac2crc`](sac-compiler-integration.md#the-configuration-sac2crc), which it
  removes afterwards.
- **`sac2c` follows symbolic links** in the files that it reads, such as those
  of `#include`, also with the feature `real-directories`. KnapSaC does not
  follow links when it finds modules and computes fingerprints (see
  [the configuration file](configuration-file.md#library)), but it does not
  check what `sac2c` reads.
- **A program that `knapsac run` starts, and a build script,** can do
  anything. Tests only run programs and build scripts whose source is pinned
  in KnapSaC's repository: their own, or those of a submodule in `vendor/`,
  such as the standard library's build script and the programs of
  IntegrationTests. Every path that KnapSaC gives them is in the test
  directory. What they run themselves, such as `flex` and `bison` in a build
  script, is not checked.

## Not chosen

- **Passing the test directory to every function.** The functions for real use
  would need an argument that only tests use. A global set does the same with
  less code.
- **One directory per process.** Unit tests and documentation tests run in one
  process, each with its own directory.
- **A directory per thread.** The threads that KnapSaC starts would not inherit
  it.
- **`TestDir` in a separate test support crate.** That crate would need
  `knapsac` as a dependency, and `knapsac` would use it in its own tests. Cargo
  then builds two copies of `knapsac` for the unit tests, each with its own
  set, and `TestDir` would add its directory to the wrong one.
- **A command-line option for the directory.** It would appear in the help of
  every user's KnapSaC.
- **Setting `HOME` for `sac2c`.** It would then not find `~/.sac2crc` and the
  standard library.
- **Redirecting paths into the test directory.** A test could then pass while
  the real program writes elsewhere.
