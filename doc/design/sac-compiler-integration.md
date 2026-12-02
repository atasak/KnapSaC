# The SaC compiler

How KnapSaC uses the SaC compiler, `sac2c`. KnapSaC calls `sac2c`, and `sac2c`
does not call KnapSaC. The first version needs no changes to `sac2c`. The exact
calls are designed on [Building and running](building-and-running.md).

This page describes `sac2c` 2.1.0 (`v2.1.0-PuurGeluk-327-g066561c7e`, on
`develop`). Paths of source files are relative to `src/libsac2c/` in the
`sac2c` repository. The thesis described a version of 2023, which `sac2c` called
KnapSaC from (ch. 10). Those changes are not in this version and are no longer
part of the design.

## Modules and programs

- **A file that starts with `module` or `class` is a module.** Anything else is
  a program (`scanparse/parser.c`). `sac2c` only knows this after parsing.
- **A module is known only by its name.** A module's tree stores only the names
  of its dependencies (`modules/dependencies.c`). Loaded modules, namespaces,
  library names and function names all use the module's name, and `use` and
  `import` have no syntax for aliases. Two modules with the same name therefore
  cannot be used in one build, and aliases would need large changes to `sac2c`.
- **Building a module gives two files:**
    - the **tree**, `lib<module>Tree<variant><ext>`, which `sac2c` loads when it
      compiles code that uses the module;
    - the **module library**, `lib<module>Mod<variant><ext>`, which the linker
      links into programs.

  `<ext>` is the extension of a shared library, such as `.so` on Linux.
  `<variant>` is empty unless the configuration sets one.

## The configuration: `sac2crc`

`sac2crc` is not a program, but `sac2c`'s configuration. `ParseResourceFiles` in
`global/resource.c` reads the file in the environment variable `SAC2CRC`, or
else the global file, or else the one from the build. It then reads the user's
`~/.sac2crc`, which is a file or a directory of files. Installed libraries, such
as the standard library, add their directories there. `sac2c -C <name>` prints
one setting, and `sac2c -prsc` prints them all.

These settings matter to KnapSaC:

| Setting | Meaning | Default |
|---|---|---|
| `TARGET_ENV`, `SBI` | The target, which is part of every output path | from the target, such as `host` and `seq` |
| `TREEPATH` | Directories to search for trees | `.` |
| `LIBPATH` | Directories to search for module libraries | `.` and `sac2c`'s runtime |
| `TREE_OUTPUTDIR` | Where `-install` writes trees: the central repository | `<prefix>/libexec/sac2c/<version>` |
| `LIB_OUTPUTDIR` | Where `-install` writes module libraries | `<prefix>/lib/sac2c/<version>/modlibs` |

`TREE_OUTPUTDIR` also holds `sac2c`'s [own modules](#the-compilers-own-modules).

## Targets

`sac2c`'s backends and variants are **targets**, chosen with `-t <name>`. The
configuration defines them, and `sac2c -list-targets` lists them. Examples from
`setup/sac2crc.pre.in` and, for CUDA, `setup/sac2crc.backend.cuda.in`:

| Target | Meaning |
|---|---|
| `seq` | Sequential code |
| `seq_checks` | Sequential code with checks at run time, the variant `-checks` |
| `mt_pth` | Multithreaded code with POSIX threads |
| `cuda` | Code for CUDA |

- **Without `-t`, the target is `default_sbi`** (`global/globals.mac`).
- **A target sets `TARGET_ENV`, `SBI` and `VARIANT`,** besides settings such as
  the C compiler's flags. `TARGET_ENV` and `SBI` are part of every output path,
  and `VARIANT` is part of the file names (`lib<module>Tree<variant><ext>`).
- **If a module is missing in the variant,** `sac2c` uses the module without a
  variant, with only a warning (`MODMfindModuleVariant` in
  `modules/modulemanager.c`).

## Where `sac2c` writes its output

For a **program**, `-o <file>` names the executable. The default is `a.out`.

For a **module** (`FMGRsetFileNames` in `global/filemgr.c`, `HandleModule` in
`modules/cctools.c`):

- **The tree** goes to `<o>/tree/<TARGET_ENV>/<SBI>/`.
- **The module library** goes to `<olib>/<TARGET_ENV>/<SBI>/`.
- **Without `-olib`**, the module library goes to the directory of `-o`.
  Without `-o`, both go to the current directory. The directory of `-o` must
  exist.
- **`-install`** writes to `TREE_OUTPUTDIR` and `LIB_OUTPUTDIR` instead.
  KnapSaC does not use it.
- **`-notree`** makes no tree.

Because the target is part of the path, one directory can hold builds for
several targets.

## How `sac2c` finds modules

`MODMfindModuleVariant` in `modules/modulemanager.c` looks for
`tree/<TARGET_ENV>/<SBI>/lib<module>Tree<variant><ext>` in each directory of the
search path for trees, and takes the first match. If a variant is set and not
found, it falls back to the module without a variant, with a warning.

### The search order

`sac2c` builds the search paths in this order (`OPTanalyseCommandline` and
`OPTcheckOptionConsistency` in `global/options.c`, `FMGRsetupPaths` in
`global/filemgr.c`, called from `global/main.c`):

1. Each `-T` and `-L` from the command line is **appended**, in the order given.
2. The environment variables `SAC_TREE_PATH` and `SAC_LIBRARY_PATH` are
   appended, then `TREE_OUTPUTDIR` and `LIB_OUTPUTDIR`, then `TREEPATH` and
   `LIBPATH`.
3. `TREE_OUTPUTDIR` and `LIB_OUTPUTDIR` are **prepended**.
4. After parsing, when the file is a module, the directory of `-o` is prepended
   to both paths (`OPTcheckOptionConsistencyForTarget`). `-olib` is then
   prepended to the path for libraries.

The search path for trees is therefore, for a module:

```text
<o> : TREE_OUTPUTDIR : -T … : $SAC_TREE_PATH : TREE_OUTPUTDIR : TREEPATH (. : standard library : …)
```

For a program, `<o>` is left out. The search path for libraries is built in
the same way, with `-olib`, `-L`, `SAC_LIBRARY_PATH`, `LIB_OUTPUTDIR` and
`LIBPATH`.

So the directories that KnapSaC passes with `-T` and `-L` come **before** the
current directory and the standard library, but **after** the module's own
output directory and the central repository of `-install`. A module that was
installed with `-install` hides a package's module with the same name.

## How `sac2c` links

- **The linker searches by name.** `AddLibDependency` in `modules/cctools.c`
  passes only `-l<module>Mod<variant>` for each module.
- **Each library directory is passed as well.** `AddModLibPath` passes
  `<directory>/<TARGET_ENV>/<SBI>` for each directory in the search path for
  libraries, in the same order, if it exists. The setting `LDPATH` gives the
  form: on Linux and macOS, `-L<dir> -Wl,-rpath,<dir>`.
- **Nothing ties a library to the tree that was loaded.** The tree and the
  library of a module are found in two separate searches. They only match if
  each package passes its directory with both `-T` and `-L`, in the same order.
- **Programs find their libraries at run time** through the `rpath`, which holds
  the absolute directories from the build. The executable does not contain the
  module libraries, only their names. When the program starts, the system's
  loader looks for them in these directories. If a library has moved or been
  removed, the program does not start. On Linux, the loader then reports
  `error while loading shared libraries`. Building the program again, or
  restoring the files, fixes this. On macOS, module libraries are built
  with the install name `@rpath/<library>.dylib`, so that the `rpath` applies
  there too.

## The compiler's own modules

`sac2c` loads two modules of its own for every program: the prelude and the
module for run-time errors (`global.preludename` and `global.rterrorname`). Their
names are fixed when `sac2c` is built: `sacprelude` and `rterror`, with the
suffix `_d` for a debug build of `sac2c`. They are installed in
`TREE_OUTPUTDIR`, which comes before every `-T`.

## Listing a file's dependencies

`sac2c -M <file>` prints the dependencies of a file and exits: the modules from
`use` and `import`, and the objects and libraries of the `linkobj` and
`linkwith` pragmas. It does not look up the modules, so it also works before the
dependencies are built. KnapSaC can use it to find the modules that a package
uses.

`parse_for_dependencies` in `scanparse/parser.c` does this:

- **The C preprocessor runs first,** with the target's macros, such as
  `SAC_TARGET_seq`, and the `-D` options. The result can therefore differ per
  target and per option. `#include` is followed, so a `use` in a header counts,
  but the headers themselves are not listed.
- **It scans tokens and does not parse.** `use X:` and a qualified name `X::`
  give the tree and the module library of `X`, and `import X:` only the tree.
  A file with a syntax error is not reported: `sac2c` still exits with 0.
- **The output is one name per line,** sorted and without duplicates:
  `lib<module>Tree<variant><ext>` and `lib<module>Mod<variant><ext>` for
  modules, the string of each `linkobj` as written, and `-l<name>` for each
  `linkwith`. `<ext>` is `TREE_DLLEXT`, also for the module library.
- **The file's own module is left out,** and nothing says whether the file is a
  module or a program, or what its module is called.
- **It needs a working configuration,** because it creates a temporary directory
  in the `TMPDIR` of `sac2crc`, like any other call.

For example, for this module (with `-t seq`):

```sac
module A;
use B: all;
import C: {f};
export all;
#ifdef SAC_TARGET_seq
use SeqOnly: all;
#endif
int g() { return D::h(); }
#pragma linkobj "x.o"
#pragma linkwith "m"
```

```text
-lm
libBMod.so
libBTree.so
libCTree.so
libDMod.so
libDTree.so
libSeqOnlyMod.so
libSeqOnlyTree.so
x.o
```

Without `-t seq`, the two lines of `SeqOnly` are missing.

## How `sac2c` finds objects

An object from `linkobj` with a relative path is looked up in this order
(`AddObjDependency` in `modules/cctools.c`), and the first one that exists is
linked:

1. the current directory;
2. the directory of `-o`;
3. the directory of the module library;
4. the directory of the source file.

If none exists, `sac2c` reports an error.

## Options

`AnalyseCommandlineSac2c` in `global/options.c` reads `sac2c`'s options. It is a
list of macros from `include/getoptions.h`, one per option:

| Macro | Kind | Example |
|---|---|---|
| `ARGS_FLAG` | A flag without an argument, matched exactly | `-g`, `-M` |
| `ARGS_OPTION`, `ARGS_OPTION_BEGIN` | An option with an argument, in the same word or the next | `-O3`, `-O 3`, `-DFOO` |
| `ARGS_OPTION_ALLOW_EMPTY` | An option whose argument may be left out | `-h`, `-h opt` |
| `ARGS_FIXED` | An option whose argument is always the next word | `-Xc -O2` |

- **An option matches by prefix, and the first match in the source order
  wins** (`CheckOption`). The rest of the word is the argument, or else the next
  word, if it does not start with `-`. So `-tseq` chooses target `seq`, and
  `-olib dir` is read as `-o lib` followed by a second source file, because `-o`
  comes before `-olib`.
- **Some options take a choice from a list** (`ARG_CHOICE`), such as
  `-mt_bind simple` or `-do cse`, and some a string of flag characters
  (`ARG_FLAGMASK`), such as `-check cb`. The lists of `-do`, `-no`, `-check`,
  `-trace`, `-profile`, `-print`, `-printfunsets` and `-feedback` come from
  `stdopt/optimize.mac` and `global/flags.mac`.
- **Only `-d` and `-#` depend on how `sac2c` was built:** they exist only
  without `DBUG_OFF`, in a debug build. `ENABLE_HASH`, `ENABLE_UUID` and
  `HAVE_GETTIME` change what an option does, not which options exist.
  `ENABLE_DISTMEM` and `ENABLE_HWLOC` are checked after the options are read
  (`OPTcheckOptionConsistency`).
- **`-I` has no effect.** It adds to a search path that nothing reads
  (`PK_imp_path`). `-cppI` gives the preprocessor's include path, and `-E` the
  linker's path for C libraries.
- **The runtime specialiser calls `sac2c` with its own options**, such as
  `-runtime` and `-rtfunname`, which are not meant for people.

`sac2c -h` prints hand-written text from `global/usage.c`, in pages chosen by
name (`-h opt`, `-h mt`, `-h all`). It is not made from the list of options and
does not match it: some options are missing, and some are listed that no longer
exist. Parts of it, such as defaults and which optimisations are on, depend on
the configuration when it runs.

## What this means for KnapSaC

- **One version of each package per build,** and no two packages with a module
  of the same name, because `sac2c` knows modules only by name.
- **All modules of one build are built for the same target,** so that `sac2c`
  never falls back to a module of another variant.
- **Each dependency is passed with `-T` and `-L` for the same directory,** so
  that the tree and the library of a module come from the same package.
- **A package module must not have the name of a module that `sac2c` finds
  through `sac2crc`,** such as one of the standard library or of
  `TREE_OUTPUTDIR`, or the name of one of the
  [compiler's own modules](#the-compilers-own-modules). Otherwise the result
  depends on the search order: a module in `TREE_OUTPUTDIR` hides the package's
  module, and a package's module hides one of the standard library. KnapSaC
  reports this as an error.
- **Builds must stay where they were linked** for as long as a program uses
  them, because of the `rpath`. Otherwise the program does not start.
- **The current directory is in the search paths,** after KnapSaC's
  directories. A `tree/` directory in the directory where `sac2c` runs could
  supply a module that no package declares. For objects of `linkobj`, the
  current directory even comes first, before the source file's directory.
- **KnapSaC must split options into words as `sac2c` does,** in the order of
  its source, to tell an option's argument from the next option (see
  [options for `sac2c`](sac2c-options.md#the-command-line)).
- **The dependencies from `sac2c -M` depend on the target and the options,**
  and must be found again when a file changes. They do not list the headers
  that a file includes, so they are not enough to tell which files a build
  used.

## Later change: link by absolute path

*The thesis, §10.3.2 and §13.1. Not in `sac2c`.*

Because the linker searches by name, it can choose a library with the right
name from the wrong directory, or an old or even a malicious one. Passing the
full path of each library instead of a directory and a name avoids this. It
needs a change to `sac2c`, which can follow the first version of KnapSaC.

| Method | Example in the thesis |
|---|---|
| Search by name (what `sac2c` does) | `gcc main.c -I/path/to/Y -L/path/to/Y -la` (Fig. 64) |
| Absolute path on Linux | `gcc main.c -I/path/to/Y /path/to/Y/liba.so` (Fig. 65) |

On macOS, the thesis builds the library with an install name that contains its
absolute path (Fig. 66). `sac2c` now uses `@rpath/<library>.dylib` instead.

The thesis leaves this change incomplete: it does not say how to build the full
path, how to apply it to all SaC libraries and their dependencies, or how
programs find the libraries at run time. §10.3.2 mainly describes linking,
whereas §13.1 describes the wrong library being loaded at run time. With the
`rpath`, both can go wrong.
