# Command-line interface

The commands work like Cargo's. This page lists every command of the first
version, and gives the rules that all of them follow: global options, how the
project is found, output, errors and exit codes. It also describes the commands
that clean up, `knapsac clean` and `knapsac cache`, and `knapsac help`. The
other commands are
described on the page of their topic.

The commands of the thesis, such as `add`, `mark-as-module`, `search` and
`package download`, are not part of this design.

## Commands

| Command | What it does | Described in |
|---|---|---|
| `knapsac init` | Makes a directory into a new project | [The configuration file](configuration-file.md#knapsac-init) |
| `knapsac update` | Chooses versions again and changes the lock file | [Versions and the lock file](versions-and-lock-file.md#knapsac-update) |
| `knapsac build` | Builds the project | [Building and running](building-and-running.md#knapsac-build) |
| `knapsac run` | Builds one executable and runs it | [Building and running](building-and-running.md#knapsac-run) |
| `knapsac debug` | Makes one call of `sac2c` with any of its options | [Building and running](building-and-running.md#knapsac-debug) |
| `knapsac clean` | Removes the project's `target/` | [Below](#knapsac-clean) |
| `knapsac cache list` | Shows the entries of the central cache | [Below](#knapsac-cache-list) |
| `knapsac cache clean` | Removes entries from the central cache | [Below](#knapsac-cache-clean) |
| `knapsac help` | Prints the help of `knapsac` or of a command | [Below](#knapsac-help) |

Commands that may follow later, such as `add` and `remove`, are in the
[implementation plan](../dev/plan/phase-18.md).

## Global options

These options are accepted by every command, anywhere before `--`:

| Option | Meaning |
|---|---|
| `--quiet` | Print no [status lines](#output), only warnings and errors. |
| `--verbose` | Also print every call of `git` and `sac2c`, with its full command line, as `Running <command line>`. |
| `--color auto\|always\|never` | Whether messages are coloured. `auto`, the default, colours them when standard error is a terminal and `NO_COLOR` is not set. |
| `--sac2c <path>` | The `sac2c` to use (see [finding `sac2c`](building-and-running.md#finding-sac2c)). |
| `-h`, `--help` | The help of `knapsac` or of the command. For `build`, `run` and `debug`, see [help](sac2c-options.md#help). |
| `--version` | KnapSaC's version, and that of `sac2c` whose options it knows. |

`--quiet` and `--verbose` together are an error.

- **KnapSaC's own options have two dashes**, apart from `-h` and the `-t` of
  `build`, `run` and `debug`. A word with one dash is an
  [option of `sac2c`](sac2c-options.md#the-command-line) in those commands, so
  short forms such as `-v`, `-q` or `-C` would clash with `sac2c`'s options of
  the same name.
- **`knapsac --version`** prints, for example:

  ```text
  knapsac 0.1.0 (options of sac2c 2.1.0)
  ```

- **`knapsac` without a command** prints its help to standard error, and exits
  with [code 2](#exit-codes).

### Environment variables

| Variable | Meaning |
|---|---|
| `KNAPSAC_HOME` | The location of the [central cache](central-cache.md#location). |
| `KNAPSAC_SETTINGS` | The [settings file](building-and-running.md#the-settings-file). |
| `KNAPSAC_INDEX` | The location of the [package index](package-index.md#its-location). |
| `KNAPSAC_SAC2C` | The `sac2c` to use, unless `--sac2c` is given (see [finding `sac2c`](building-and-running.md#finding-sac2c)). |
| `NO_COLOR` | No colours with `--color auto`. |
| `KNAPSAC_TEST_DIR` | The test directory, required by a build without `real-directories` (see [restricted file access](file-access.md#the-test-directories)). |

## Finding the project

`update`, `build`, `run`, `debug` and `clean` work on a project. KnapSaC looks
for `KnapSaC.toml` in the current directory, and then in each parent directory,
as Cargo does. The nearest one is the project, so in a package inside another
package, the inner one is used. If there is none, the error says so and
suggests `knapsac init`.

There is no option to name another directory: Cargo's `-C` is an option of
`sac2c`. The developer changes to the project's directory instead.
`knapsac init` has its own `--path`.

## Output

- **All messages go to standard error:** status lines, warnings and errors.
- **Standard output is for results only:** the help, the version, the list of
  [`knapsac cache list`](#knapsac-cache-list), and the program that
  `knapsac run` runs. Its output can therefore be redirected or piped without
  KnapSaC's messages.
- **A status line** starts with a verb that says what happens, such as
  `Compiling`, `Updating`, `Moving`, `Removed` or `Finished`. With colours, the
  verb is green and bold. `--quiet` leaves them out.
- **The output of `sac2c`** is shown as described in
  [building](building-and-running.md#output-and-failures).

## Errors and warnings

An error is one line that starts with `error:`, followed by lines indented by
two spaces with details and, where there is one, a suggestion:

```text
error: package fft is not in the package index (https://www.sac-home.org/knapsac/index.toml)
  matrix depends on fft ^0.3
  To use a package from a Git repository, give its URL:
    fft = { git = "https://…", version = "0.3" }
```

A warning has the same form, with `warning:`. With colours, `error:` is red and
`warning:` yellow. A command stops at its first error, except that a build
waits for the calls of `sac2c` that are running (see
[building](building-and-running.md#output-and-failures)).

## Exit codes

| Code | When |
|---|---|
| 0 | The command succeeded. |
| 1 | An error, such as an invalid `KnapSaC.toml`, a conflict, a failed download or a module that `sac2c` could not compile. |
| 2 | The command line is wrong: an unknown command or option, also an unknown or refused option of `sac2c`, or a missing or invalid argument. KnapSaC checks this before anything else runs. |
| 130 | The user stopped KnapSaC with Ctrl-C. |

- **`knapsac run` exits with the program's exit code**, and `knapsac debug`
  with that of `sac2c`. A 1 from `knapsac run` can therefore come from KnapSaC
  or from the program; the message on standard error tells them apart.
- **If the program or `sac2c` is killed by a signal `n`,** KnapSaC exits with
  `128 + n`, as shells do, and prints, for example:

  ```text
  error: bench was killed by signal 11 (SIGSEGV)
  ```

  For Ctrl-C, which stops both KnapSaC and the program, it prints nothing and
  exits with 130. While the program runs, KnapSaC itself does not stop on
  Ctrl-C, but waits for the program.
- **An error that depends on the project's files is code 1,** also when it is
  about an argument. For example, an executable of `knapsac run` that the
  project does not have is code 1, because KnapSaC must read `KnapSaC.toml` to
  know it.

## `knapsac clean`

```text
knapsac clean
```

Removes everything in the project's [build directory](building-and-running.md#in-target),
`target/`, except `target/build.lock`. The executables in `target/` are removed
too. The central cache does not change.

- **It holds `target/build.lock`**, and so waits for a command that builds the
  project, as builds wait for each other (see
  [the project lock](building-and-running.md#the-project-lock)). It does not
  wait for a program that `knapsac run` started. The lock file stays: removing
  it while another command waits for it would let two commands build the
  project at once.
- **Directories get write permission back first**, for the owner, because a
  build script may leave a read-only directory in its output. Symbolic links
  are removed, not followed.
- **It prints what it removed**, as `Removed 1204 files, 312.5 MiB`.
- **Without `target/`,** it does nothing and succeeds.

## `knapsac cache list`

```text
knapsac cache list [--unused-days <n>]
```

Shows the [central cache](central-cache.md): its location on standard error,
and on standard output one line per entry, with its last use, its size and its
path in the cache, oldest first, and then the total:

```text
Cache: /home/me/.cache/knapsac
2026-09-14   2.1 MiB  src/fft-8c21d07e95a3b146/a4e17c3b90d25f68e1b7c4a09d3f62e85b1c7a40
2026-11-30 812.0 KiB  build/fft-8c21d07e95a3b146/Fft/a91c3e07b25d64f8
2026-12-01   6.4 MiB  src/numerics-3f9a0c1d2b4e5f60/3147391d946bb4b6c68edd901f2add6ac1f31f8c
         -   4.0 KiB  manifest/numerics-3f9a0c1d2b4e5f60/3147391d946bb4b6c68edd901f2add6ac1f31f8c
         -   1.2 KiB  scan/fft-8c21d07e95a3b146/a4e17c3b90d25f68e1b7c4a09d3f62e85b1c7a40/0e4b7d9a1c2f3e58.toml
         -  38.5 KiB  index
Total: 6 entries, 9.3 MiB
```

- **The last use** is the day of the latest [recorded use](central-cache.md#layout):
  for a source entry its `.used`, and for a build entry the latest of its
  `.compiled`, its `.ran` and the last access of its module libraries, and for
  a script entry the latest of its `.compiled`, its `.ran` and the last access
  of its shared libraries. Manifest
  entries, scan entries and the copy of the index record no use, and show `-`.
- **`--unused-days <n>`** shows only the entries that
  `knapsac cache clean --unused-days <n>` would remove.
- **It holds the shared lock on `cache.lock`**, as every command that uses the
  cache.
- **Only a directory with `version` is a cache** (see
  [the central cache](central-cache.md#only-a-cache-is-used)). If the location
  is missing, or a directory that may become a cache, such as an empty one,
  it shows `Total: 0 entries, 0 B`, and creates nothing. Any other directory
  without `version` is an error that says it is not a KnapSaC cache, and so is
  a `version` of another format.

## `knapsac cache clean`

```text
knapsac cache clean (--unused-days <n> | --all) [--dry-run]
```

Removes entries from the central cache. Everything in it can be made again, so
this never loses work (see
[the central cache](central-cache.md#everything-that-is-missing-is-made-again)).

| Option | Meaning |
|---|---|
| `--unused-days <n>` | Remove the source entries, build entries and script entries whose last use is more than `n` days ago, as `knapsac cache list` shows it. |
| `--all` | Remove every entry, including manifest entries, scan entries and the copy of the index. |
| `--dry-run` | Show what would be removed, in the form of `knapsac cache list`, and remove nothing. |

One of `--unused-days` and `--all` must be given, so that nothing is removed by
a default that the user did not choose.

- **It holds the exclusive lock on `cache.lock`**, and so waits until no other
  KnapSaC process uses the cache (see
  [the central cache](central-cache.md#removing-entries)).
- **Before it removes anything,** it prints a warning if it will remove build
  entries or script entries, because programs that were built earlier find
  their module libraries, and the shared libraries of build scripts, there:

  ```text
  warning: removing 12 builds of modules and 2 outputs of build scripts
    Programs that were built earlier and use them do not start when run
    directly, until `knapsac build` or `knapsac run` builds them again.
  ```

  Without script entries, the first line is `removing 12 builds of modules`,
  and without build entries `removing 2 outputs of build scripts`.

  With `--dry-run`, it prints the same warning.
- **Each entry is first renamed into `tmp/`, and then deleted**, together with
  the files that record its use. Leftovers in `tmp/` are always removed. A
  source entry is read-only, so its directories get write permission back
  first (see [the central cache](central-cache.md#making-an-entry)).
- **It removes the files in `locks/`**, also with `--unused-days`. No other
  process can hold or wait for one while it holds the exclusive lock (see
  [the central cache](central-cache.md#using-the-cache-at-the-same-time)).
  `cache.lock`, `version` and the directory `locks/` stay.
- **It prints what it removed**, as `Removed 37 entries, 1.2 GiB`.
- **Only a directory with `version` is a cache**, as for
  [`knapsac cache list`](#knapsac-cache-list). If the location is missing, or
  a directory that may become a cache, it removes and creates nothing, and
  succeeds. Any other directory without `version`, or a `version` of another
  format, is an error, and nothing is removed.

## `knapsac help`

```text
knapsac help [<command> [<subcommand>]] [<page>]
```

Prints the same help as `-h`: `knapsac help` that of `knapsac -h`, and
`knapsac help <command>` that of `knapsac <command> -h`, also for a command
with subcommands, such as `knapsac help cache clean`. `knapsac help help`
prints the help of `help`.

- **The help goes to standard output,** and the command exits with 0. This
  differs from `knapsac` without a command, which is a mistake in the command
  line (see [global options](#global-options)).
- **A page of `sac2c`'s help** may follow `build`, `run` and `debug`:
  `knapsac help build opt` is `knapsac build -h opt` (see
  [help](sac2c-options.md#help)). These commands have no subcommands, so the
  word cannot be mistaken for one.
- **An unknown command** is the same error as `knapsac <command>` with that
  command, and exits with [code 2](#exit-codes). So is a word after a command
  that has no pages, such as `knapsac help clean all`.

Clap's own `help` subcommand is turned off. Its help would leave out the
targets and the options of `sac2c` that `-h` shows.

## Not chosen

- **Short forms of KnapSaC's options,** such as `-v` and `-q`. They are
  options of `sac2c`.
- **Cargo's exit code 101** for KnapSaC's own errors, which would tell them
  apart from a program's 1 in `knapsac run`. 1 is the usual code, and the
  message tells them apart.
- **A default for `knapsac cache clean`,** such as removing what was not used for
  90 days. Removing build entries stops programs that were run directly, so
  the user chooses what is removed.
- **Removing entries automatically** after some time, as Cargo does. A
  program that is run directly would stop working without a command of the
  user (see [the central cache](central-cache.md#removing-entries)).
