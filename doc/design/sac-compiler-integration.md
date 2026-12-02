# SaC compiler integration

> **Old contents.** Step 10D2 rewrites this page as *The SaC compiler*: how
> KnapSaC uses `sac2c`. Until then, it describes the previous design, in which
> `sac2c` called KnapSaC. Changes I to IV are no longer part of the design.
> Linking by absolute path ([change V](#change-v-link-by-absolute-path)) and the
> [background on how SaC finds modules](#background-how-sac-finds-modules) are
> kept.

This page describes the changes to the SaC compiler, `sac2c`, that let it use
KnapSaC (thesis ch. 10, pp. 50–55). It also covers the parts of SaC needed to
understand them (ch. 9). The general design is in
Compiler integration.

The thesis says that changes I to IV were implemented and that **change V was
not** (§10.4). This is about the compiler in 2023, not its current state.

## Background: how SaC finds modules

- Within a compilation, a module identifier always refers to the same module
  (§9.2). Two modules with the same name cannot be used directly (§9.4.1).
- Compiled modules are placed under `tree/host/`. The compiler builds a relative
  path to the library, called `treerelpath` (§9.3, Figs. 61 and 62):

  | System | `treerelpath` |
  |---|---|
  | Linux | `tree/host/lib{MODULE_NAME}Tree.so` |
  | macOS | `tree/host/lib{MODULE_NAME}Tree.dylib` |

- Without KnapSaC, the compiler looks for this file in the output directory and
  in the paths from `sac2crc`, the SaC resource system (§10.1.2).
- A module's `sac2crc` entry gives the location of its artifacts. The compiler
  does not create these entries. This is done manually, often with CMake (§9.3).
- The linker gets module names and a list of directories: the output directory
  and all `sac2crc` paths. The order of the directories determines which of
  several libraries with the same name is used (§9.3, §9.4.1).

Choosing the right directory for one module is not enough. Suppose a program
needs `b` from `Y` and `a` from `X`, but `X` also contains a `b`. Both directories
are passed to the linker, so it may use the wrong `b` (§9.4.1).

## Overview

Three compiler phases are affected (Fig. 58):

| Phase | Name | Purpose | Changes |
|---|---|---|---|
| 1 | `scp` | Loading the SaC program | I, II and III |
| 3 | `mod` | Running the module system | III |
| 22 | `icc` | Creating binary code | IV and V |

```text
scp (1)   register the file -> parse, resolve and load modules
          -> after parsing: mark the file if it is a module
mod (3)   resolve and load modules with the same code
icc (22)  pass the stored output locations to the linker
```

Two rules apply to the changes (ch. 10, p. 50):

- Every change that uses KnapSaC first checks that it is installed, so the
  updated compiler also works without it.
- The compiler must keep all features it has without KnapSaC. `sac2crc`
  therefore remains available as the fallback mechanism.

## Change I: register the file

*Phase 1, §10.1.1.*

To finish parsing, `sac2c` needs the whole abstract syntax tree, including those
of all dependencies (§10.1). KnapSaC needs to know the current file before it can
look up its dependencies. However, the compiler learns whether the file is a
module only after parsing.

Registration is therefore split in two:

1. **Before parsing**, check whether the file is registered. If not, run
   `knapsac add <SOURCE_FILE> <OUTPUT_DIRECTORY>`. For now, the file counts as an
   executable.
2. **After parsing**, if the file is a module, run
   `knapsac mark-as-module <SOURCE_FILE> <IDENTIFIER>`.

## Change II: find dependencies

*Phase 1, §10.1.2.*

When checking whether a module's library exists, the compiler follows the
resolution procedure. That
procedure differs from the thesis: if there is no recorded dependency, what
`sac2crc` finds is always one of the candidates. The steps below are **the
version in the thesis**. In KnapSaC, one `resolve` operation replaces steps 1 to
3. The compiler passes what `sac2crc` found to it. Phase 4 decides the exact
interface. Change III below also refers to the steps in the thesis:

1. Check whether the current file already has this dependency.
2. If not, add it:
   - If KnapSaC does not know the module name, assume that the old system can
     find it. Add it with `dependencies … add stray-module`.
   - If KnapSaC knows the name, use `search` to get the source path. If there are
     several candidates, the developer chooses. Choice 0 means `sac2crc`. Use the
     source path to add the dependency.
3. Get the output location with `dependencies … get`.
4. Let the compiler's file manager check whether the library exists. This is
   code inside `sac2c`, not a separate tool (footnote 36).

## Change III: load dependencies

*Phases 1 and 3, §10.1.3 and §10.2.*

The compiler may load a module before the code from change II checks whether it
exists. The loading code must therefore also do steps 1 to 3 of change II. Then
it:

1. **stores the output location** for the linker;
2. uses it to create the module path needed elsewhere in the compiler.

§10.1.3 contrasts the file manager returning true or false with returning the
library path. Its wording ("previously" and "now") does not make clear whether
the path was already returned before KnapSaC.

Phase 3 calls the same loading code, so it needs no separate change (§10.2).

## Change IV: pass locations to the linker

*Phase 22, §10.3.1.*

Pass the output locations stored in phases 1 and 3 to the linker, together with
the existing arguments. Without this, the linker would not search the locations
from KnapSaC.

This lets the linker **find** the libraries but does not guarantee that it
**chooses** the right ones, because it still searches by name.

## Change V: link by absolute path

*Phase 22, §10.3.2. Designed but not implemented (§10.4); the first item of
future work (§13.1).*

Searching by name can lead to the wrong library, an old version or even a
malicious one. To avoid this, pass the full path of each library instead of a
directory and a name. KnapSaC supplies the information needed to find that path.

| Method | Example in the thesis |
|---|---|
| Search by name (current SaC method in the thesis) | `gcc main.c -I/path/to/Y -L/path/to/Y -la` (Fig. 64) |
| Absolute path on Linux | `gcc main.c -I/path/to/Y /path/to/Y/liba.so` (Fig. 65) |

In these examples, `-I` is the path to the headers, `-L` is a directory with
libraries, and `-la` searches for `liba.so` or `liba.dylib` (footnote 37).

On macOS, the library itself must also be built with an *install name* that
contains its absolute path. `dyld` uses this name to find the library. The thesis
gives this command (Fig. 66):

```text
gcc -dynamic-lib a.c -o liba.dylib -install-name "/path/to/Y/liba.dylib"
```

The options are copied from the thesis and have not been tested. Check their
spelling against the toolchain's documentation before using them.

According to the thesis, this makes sure that only the specified libraries are
used, and solves the problems from §9.4.1.

## How this affects the three problems

| Problem | With KnapSaC | Remaining limits |
|---|---|---|
| Name clashes | The developer chooses between modules with the same name, and the choice is stored. | Change V is needed to make the linker follow the choice. One program still cannot use two modules with the same name directly. |
| Versions | Versions of a package can be installed side by side, and a dependency stores one version. | SaC has no versions and uses one module per name (§9.4.2). Dependencies on package modules were not tested (§13.3.3). |
| Reproducibility | Stored choices and package manifests replace part of the manual work described in §9.4.3. | Guarantees depend on the kind of module. Compiler settings are not stored, except the output option for packages. |

The table combines chapters 7, 9, 10 and 13. Although chapter 10 says it will
show how KnapSaC tackles the three problems, it does not discuss each one.

## Gaps and contradictions

Problems that also apply to other compilers are listed in
Dependency resolution. They
include the wrong `has` command, adding package modules, choice 0 and prompts.
These are specific to SaC:

- **Checking for registration.** For change I, §10.1.1 names `knapsac-get` for
  looking up a known file. It does not name a command for the check before
  `add`. `has by-source` fits this purpose.
- **Changed output directory.** Change I does nothing if the file is already
  registered. The thesis does not say how to store a new output directory, which
  §7.4.2 requires.
- **Compiling package modules.** The thesis does not say how change I recognizes a
  file that belongs to a package. Adding it as an item would register it twice.
- **Failed parsing.** A module first counts as an executable. The thesis does not
  say what should happen to this entry if parsing fails.
- **Default search path.** §9.3 says that `sac2c` searches the *current working
  directory* by default, while §10.1.2 says the *output directory*. They can be
  different.
- **Mistake in the linker example.** In §9.3 (p. 47), the `sac2crc` path for `c`
  is `/path/to/X`. Figure 53 places `c` in `Y`, so it should be `/path/to/Y`.
- **Wrong caption.** Figure 65 shows linking by absolute path, but its caption
  mentions directories and identifiers, as Figure 64's does.
- **Change V is incomplete.** The thesis does not say how to build the full
  library path, apply this to all SaC libraries, or handle dependencies of those
  libraries. It also does not discuss library lookup at run time on Linux.
  §10.3.2 mainly describes linking, whereas §13.1 describes the problem as the
  wrong library being loaded at *run time*.
- **Moved libraries on macOS.** The install name contains an absolute path. The
  thesis does not discuss what happens if the library is moved.
