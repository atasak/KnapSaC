# Options for `sac2c`

`sac2c`'s options, such as `-O3`, `-g` or `-check c`, are options of
`knapsac build`, `knapsac run` and `knapsac debug` too. Options with one dash
belong to `sac2c`, and KnapSaC's own options have two dashes, such as `--jobs`.
A project can also record options in [profiles](#profiles).

- **Every module of a build gets the same options,** also the modules of
  dependencies, so that they fit together.
- **The options are part of every build:** an input of the
  [build key](building-and-running.md#build-keys) and of the
  [fingerprint](building-and-running.md#fingerprints-what-changed-in-target), in
  their order, because `sac2c` reads them in order. Options that
  [only change the output](#classes-of-options) are left out.
- **KnapSaC knows every option of `sac2c`,** from a [table](#the-table) that
  its own build extracts from `sac2c`'s source code. An option that the table
  does not know is an error.
- **Options are passed as they were written.** `-O3` stays `-O3` and is not
  changed into `-O 3`. Only [paths](#paths) are changed. The
  [build key](building-and-running.md#build-keys) counts each option by its
  name and argument, so `-O3` and `-O 3` give the same key, and the
  `build.toml` of an entry shows the form of the build that made it.

How `sac2c` itself reads its options is described on
[the SaC compiler page](sac-compiler-integration.md#options).

## The command line

```text
knapsac build -t seq -O3 --jobs 4 -check c -DFAST --profile release
```

KnapSaC goes over the words in order:

- **A word with two dashes** is KnapSaC's own option, such as `--jobs 4`.
- **A word with one dash** is found in the table by the same rules as
  `sac2c`: by prefix, with the first match in the order of `sac2c`'s source.
  The kind of the option says whether the next word is its argument. Only then
  does KnapSaC look at which option it is, so `-trace a` is `-trace` with the
  flags `a`, because `-trace` comes before `-t` in `sac2c`'s source, and not
  `-t` with the target `race`.
- **`-t` and `-target`** choose the [target](building-and-running.md#targets),
  also joined to the name, as in `-tseq`, as `sac2c` allows.
- **`-h` and `-help` without an argument** are KnapSaC's [help](#help), and
  `-h <page>` or `-h<page>` is a page of `sac2c`'s help. `--help` is KnapSaC's
  help too. So in `knapsac run -h bench`, `bench` is a help page, not the
  executable.
- **Every other option** is an option of `sac2c`.
- **A word without a dash** that is not the argument of an option is the
  command's own argument, such as the executable of `knapsac run`.
- **After `--`,** the words are the arguments of the program that
  `knapsac run` runs.

KnapSaC's own options and `sac2c`'s may be mixed. `sac2c`'s keep their order.
KnapSaC's own options are then parsed as usual (with clap).

Before anything else runs, KnapSaC checks each option of `sac2c`: its name, and
for options with a list, the choice or the flag characters, such as the `c` of
`-check c`. Numbers and ranges are left to `sac2c`, which reports them at its
first call.

```text
error: unknown option of sac2c: -fast
  KnapSaC knows the options of sac2c 2.1.0. See `knapsac build -h`.
```

```text
error: -check x: x is not a flag of -check
  The flags of -check are a, c, p, g, b, t, m, e, h and d.
```

## Classes of options

Each option of the table has a class:

| Class | In `build` and `run` | In `debug` | Options |
|---|---|---|---|
| Allowed | yes | yes | all options that are not listed below |
| Output only | yes, for `target/` | yes | `-v`, `-colors`, `-cti-message-length`, `-cti-no-color`, `-cti-no-source`, `-cti-no-hint`, `-cti-no-explain`, `-cti-single-line`, `-cti-primary-header-format`, `-cti-continuation-header-format`, `-print`, `-printstart`, `-printstop`, `-printfun`, `-printfunsets` |
| Debug | with `--debug` | yes | `-d`, `-#` |
| Controlled by KnapSaC | no | yes | `-o`, `-olib`, `-T`, `-L`, `-M`, `-notree` |
| Never | no | no | `-install` |
| Stops or replaces the build | no | yes | `-b`, `-c`, `-cc`, `-stop`, `-C`, `-prsc`, `-V`, `-VV`, `-libstat`, `-plibsac2c`, `-list-targets`, `-noprelude`, `-nosaclibs` |
| Internal to `sac2c` | no | yes | `-runtime`, `-rt_old_mod`, `-rt_new_mod`, `-rttypeinfo`, `-rtshapeinfo`, `-rtfunname`, `-rtnewname`, `-on_demand_lib` |
| No effect | no | no | `-I` |

`-t`, `-target`, `-h` and `-help` are not passed to `sac2c` but read by
KnapSaC, as described [above](#the-command-line).

- **Allowed** are, for example, `-O`, `-do` and `-no`, `-check`, `-trace`,
  `-profile`, the options of the backends (`-mt_*`, `-cuda_*`, `-gpu_*`,
  `-distmem_*`), `-g`, `-D`, `-cppI`, `-E`, `-Xc` and the other `-X` options,
  and `-tog`.
- **Output only** are the options that change only what `sac2c` prints, not
  what it makes: `-v`, the options for the form of messages, and the options
  that print the program between phases, such as `-printstart`. They do not
  stop the build. They are left out of
  [build keys](building-and-running.md#build-keys), fingerprints and the calls
  of `sac2c -M`, and passed only for modules and executables in `target/`,
  because the output of a module in the cache is not shown (see
  [output and failures](building-and-running.md#output-and-failures)).
- **`-install`** writes into `sac2c`'s installation, so no command accepts it,
  also with [`real-directories`](file-access.md#the-feature-real-directories):

  ```text
  error: -install writes into sac2c's installation, so KnapSaC never passes it
  ```
- **Debug options** exist only in a debug build of `sac2c`. KnapSaC does not
  check how `sac2c` was built: a release build rejects them itself.
- **Each refused class has its own message,** which names the reason. For the
  classes that `knapsac debug` allows, the message suggests it:

  ```text
  error: -b stops the build, so knapsac build does not accept it
    To debug sac2c, use `knapsac debug <unit> -b …`.
  ```

  ```text
  error: -I has no effect in sac2c
    For the preprocessor's include path, use -cppI.
  ```

- **KnapSaC does not repeat `sac2c`'s own checks.** An option that `sac2c`
  rejects or replaces, such as `-maxrecinl`, which it has switched off, or
  `-ccflag`, which it replaced by `-Xc`, is allowed, and `sac2c` reports it.

## Paths

`sac2c` runs in an [empty directory](building-and-running.md#the-working-directory),
so a relative path that it uses while compiling would point into that
directory. KnapSaC therefore makes the paths of `-E` and `-cppI` absolute:

- **on the command line,** relative to the current directory;
- **in a [profile](#profiles),** relative to the project's directory.

The absolute path is then part of the build key, which is right, because it
changes what is built.

Other paths are passed as they are:

- **Files that the program uses when it runs,** such as `-mt_smart_filename`,
  `-st-filename`, `-csdir` and `-csfile`, are relative to the directory where
  the program runs.
- **Paths inside the strings of `-Xp`, `-Xc`, `-Xl`, `-Xtc` and `-Xtl`** are
  not known to KnapSaC, and must be absolute.

## Several targets

`knapsac build` can [build several targets at once](building-and-running.md#targets),
and all of them get the same options. Some options apply only to some targets,
such as `-mt_bind` or `-cuda_async_mode`. KnapSaC passes them to every target:
`sac2c` ignores or adjusts options that do not apply to a target, as it does
when it is called for that target alone. For example, it sets `-numthreads` to 1
for a target without threads. `sac2c`'s source does not say which option
applies to which target, so KnapSaC keeps no such list.

## Profiles

A profile is a named list of options in the project's `KnapSaC.toml` (see
[the configuration file](configuration-file.md#profiles)):

```toml
[profile.release]
sac2c = ["-O3", "-maxoptcyc", "20"]

[[executable]]
name = "bench"
main = "src/bench.sac"
profile = "release"
```

- **The library and each executable of the project are built with** the
  profile of `--profile <name>`, if it is given; else, for an executable, the
  profile of its `profile` field; else no profile. The library has no `profile`
  field.
  `--profile default` means no profile, also for an executable that has one.
- **The options of the profile come first,** and those on the command line
  after them.
- **The library and the executables that get different options are separate
  builds,** like [targets](building-and-running.md#targets): each has its own
  module graph, and its own directory in
  [`target/`](building-and-running.md#in-target), named after the profile, or
  `default`. They share the `--jobs` limit, and a failure stops all of them. A
  module that several builds need with the same options is built once.
  Switching between profiles therefore builds nothing again.
- **A profile is checked against the table only when it is used.** A
  `KnapSaC.toml` with a profile for a newer `sac2c` can still be used without
  it.
- **The profiles of dependencies are ignored,** also those of path
  dependencies, and so are the `profile` fields of their executables. The
  project decides the options of the whole build.

## `knapsac debug`

`knapsac debug` makes one call of `sac2c` on one module or program, with any
option of the table, to debug `sac2c` itself. It is described on
[building and running](building-and-running.md#knapsac-debug).

## Help

`knapsac build -h` prints KnapSaC's own options, `-t`, and the options of
`sac2c` from the table by name, grouped by [class](#classes-of-options).
`knapsac build -h <page>` runs the installed `sac2c -h <page>` and prints its
output, such as `-h opt` for the optimisations. This text cannot be taken from
the source code when KnapSaC is built: it is written by hand, separately from
the options, and parts of it depend on the installed `sac2c` and its
configuration (see [the SaC compiler](sac-compiler-integration.md#options)).
`knapsac run -h` and `knapsac debug -h` work in the same way.

## The table

### How it is made

KnapSaC's build extracts the table from the source code of `sac2c`. The source
code is a Git submodule of KnapSaC, in `vendor/sac2c/`, pinned at a release of
`sac2c`. A new `sac2c` with other options means a new version of KnapSaC.

`build.rs`, in the crate that holds the table:

1. **Takes the function `AnalyseCommandlineSac2c`** out of
   `src/libsac2c/global/options.c`, by its text: from its header to the `}` at
   the start of a line.
2. **Runs the C preprocessor on it**, through the C compiler that the `cc` crate
   finds (`cc::Build::expand`), with KnapSaC's own version of `getoptions.h`. In
   that version, each macro writes a record instead of code, such as
   `@FLAG "g"` or `@CHOICE "simple"`. `#include "optimize.mac"` and
   `#include "flags.mac"` are found in `sac2c`'s source, and fill in the lists
   of `-do`, `-no`, `-check` and the others. No other header is needed.
3. **Runs it twice,** with and without `DBUG_OFF`. Options found only without
   it are debug options.
4. **Writes `sac2c_options.rs` to `OUT_DIR`,** in Cargo's `target/`, not to the
   repository. It is an array in the order of `sac2c`'s source, with one entry
   per line: the name, the kind (flag, option, option with an optional argument,
   fixed), the choices or flag characters, whether it is a debug option, and
   its class. The program includes it with `include!`.

If the function contains a macro that KnapSaC's `getoptions.h` does not know,
the build fails with a message that names it. Building KnapSaC needs a C
compiler, which `sac2c` needs anyway.

### The classes

The class of each option is in `build/sac2c-options.rs`, in KnapSaC's
repository. It holds one Rust expression, a list of pairs of an option's name
and its class, such as `("O", Allowed)`, which `build.rs` takes in with
`include!`. So `build.rs` parses nothing, and the compiler checks every class.
The list holds **every** option of the table. `build.rs` fails if the table has
an option that the list does not hold, or the list holds an option that the
table does not have, with a message that names it. Updating the submodule to a
new `sac2c` therefore means deciding about every new option.

A data file, such as RON, was not chosen for the list: `build.rs` would need a
parser for it, and a misspelled class would only show when it reads the file.

### The version

`build.rs` takes the version of the table from `git describe --tags` in the
submodule, as `sac2c`'s own build does, such as `v2.1.0-PuurGeluk`. It stops
with an error if the submodule is not a Git repository of its own, for example
in sources without its `.git`, because Git would then describe an outer
repository. KnapSaC
compares its release number, `2.1.0`, with that of `sac2c -V`. If they differ,
it prints a warning once per command, and continues:

```text
warning: sac2c 2.2.0 is installed, but this KnapSaC knows the options of sac2c 2.1.0
```

A development build of the same release, such as
`2.1.0-PuurGeluk-327-g0665`, gives no warning.

## Not chosen

- **Options for `sac2c` only behind a prefix**, such as `--sac2c=-O3`.
  KnapSaC's own options have two dashes, so `sac2c`'s can be given as they are.
- **Passing unknown options on to `sac2c`.** A typing error would only show at
  the first call, and could end up in the build key of entries in the cache.
- **Writing options in one form,** such as `-O 3` for `-O3`. Joining an option
  and its argument can match an earlier option of `sac2c`: `-cc` with `flag`
  becomes `-ccflag`.
- **Taking the help text from `sac2c`'s source.** It does not match the options
  and depends on the installed configuration.
- **Writing the table as a data file read when KnapSaC runs,** such as RON. Rust
  source needs no parsing at run time and is checked by the compiler.
- **A profile on a library.** A library's modules are also built for the
  executables that use them, so the library's profile would not decide them.
- **Passing an executable's profile only to `knapsac run`.** `knapsac build`
  and `knapsac run` would then keep building the same modules again, with
  other options.
- **Checking which options apply to which target.** `sac2c`'s source has no
  such information.
