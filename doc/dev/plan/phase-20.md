# Phase 20: build scripts and C code

This phase lets a package compile its own C code before `sac2c` builds it,
from C files that it declares or with a build script, as in Cargo. Many SaC
modules link against C files or libraries that must be built first. It comes
from the user's own review points.

- [x] **Design steps** (*Steps and phases* in doc/dev/claude.md).

**Custom build scripts.** A package can say how its C files are compiled, so
that KnapSaC builds them before the package's modules, both in the project and
for a dependency in the [central cache](../../design/central-cache.md). The
objects are then linked through `#pragma linkobj` and `#pragma linkwith`, which
`sac2c` looks up as the
[design](../../design/sac-compiler-integration.md#how-sac2c-finds-objects)
describes.

**The SaC FFI.** The SaC tutorial, in `target/claude/tutorial.pdf`, explains how
SaC's foreign function interface works and how to use it. The design builds on
it, and describes what a package needs from KnapSaC for it.

- [x] 20D1: **The SaC FFI** (stands alone). Describe on
  [the SaC compiler](../../design/sac-compiler-integration.md) how SaC calls C,
  from §9.1 of the tutorial and `sac2c`'s source: `external` and its pragmas
  `linkobj`, `linkwith`, `header`, `linksign`, `linkname`, `sacarg` and
  `ctype`, `sac_int` and `sacinterface.h`. Describe how `sac2c` finds and links
  objects, which go into the module library only (`TableEntriesFoldFun` in
  `modules/dependencies.c`), and libraries of `linkwith`, which are passed on to
  every program that uses the module and are found through `-E` and `LIBPATH`.
  Describe `sac2c -cc ccmod`, which compiles a C file with the target's C
  compiler and flags, and how the file of a `#pragma header` is found when the
  generated C is compiled. End with what a package needs from KnapSaC.

- [ ] 20D2: **The C files of a package** (20D1). Design the fields in
  `KnapSaC.toml` that declare a package's C files, with C flags and include
  directories, and their compilation with `sac2c -t <target> -cc ccmod`, the
  commands of a module's generated C, and not `ccrmod` as in the standard
  library. Decide where the `.i` file goes that `ccmod` leaves beside the
  object. Pass the directories of the package's headers with
  `-Xp -I<absolute dir>` to its modules and to every module and program that
  uses them, directly or indirectly, because `sac2c` copies a module's
  `#pragma header` into each of them
  ([calling C](../../design/sac-compiler-integration.md#what-happens-to-the-pragmas)).
  Decide where the objects go in the cache and in `target/` so that `linkobj`
  finds them, through the directory of `-o`, which `sac2c` searches before the
  source file's directory: built once per package and placed with every module
  that names them, or built per module. Cover the build key and the
  fingerprint, a C file that several modules use, the errors, and an example.
  Add the implementation steps.

- [ ] 20D3: **Build scripts** (20D2). Design how a package declares a build
  script and what runs it; what it gets, such as an output directory, the
  target, the path of `sac2c`, the package's directory and the build's options;
  what it may produce, objects for `linkobj` and libraries for `linkwith`
  (20D4); when it runs, once per package and build identity before the
  package's modules, as an entry of its own in the cache or with a fingerprint
  in `target/`; and its output and failures. Describe that a build script runs
  code from dependencies, and how tests keep it inside the test directory
  ([restricted file access](../../design/file-access.md)). Add the
  implementation steps.

- [ ] 20D4: **Libraries for `linkwith`** (20D2, 20D3). Design the libraries
  that a package builds from its C files or with its build script: static or
  shared, and where they go. Pass their directory with `-E` to the module and
  to every module and program that uses it, directly or indirectly, in a fixed
  order as for `-T` and `-L`. Cover the `rpath` at run time, the build key,
  and the checks, such as a missing library and two packages with a library of
  the same name. Add the implementation steps.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
