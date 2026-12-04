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

- [x] 20D2: **The C files of a package** (20D1). Design the fields in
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

- [x] 20D3: **Build scripts** (20D2). Design how a package declares a build
  script and what runs it; what it gets, such as an output directory, the
  target, the path of `sac2c`, the package's directory and the build's options;
  what it may produce, objects for `linkobj` and libraries for `linkwith`
  (20D4); when it runs, once per package and build identity before the
  package's modules, as an entry of its own in the cache or with a fingerprint
  in `target/`; and its output and failures. Describe that a build script runs
  code from dependencies, and how tests keep it inside the test directory
  ([restricted file access](../../design/file-access.md)). Add the
  implementation steps.
  From 20D2: a build script is where a package gives flags for its own C files,
  and makes an object from several C files. Decide how an object that the
  build script makes passes the check for an object that is not there.

- [x] 20D4: **Libraries for `linkwith`** (20D2, 20D3). Design the libraries
  that a package builds from its C files or with its build script: static or
  shared, and where they go. Pass their directory with `-E` to the module and
  to every module and program that uses it, directly or indirectly, in a fixed
  order as for `-T` and `-L`. Cover the `rpath` at run time, the build key,
  and the checks, such as a missing library and two packages with a library of
  the same name. Add the implementation steps.
  From 20D2: C files are not declared, but found from the objects of
  `linkobj`. Decide whether a library is found from `linkwith` in the same
  way, or only made by a build script.
  From 20D3: a build script writes into `KNAPSAC_OUT_DIR`, which in the cache
  is `tmp/<entry>` while it runs and a script entry afterwards, so a library
  there must not depend on its own path, and the `rpath` must point to the
  script entry. A script entry then has to stay while a program uses it, which
  its use files and `knapsac cache clean` must cover.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 20I1: **Finding C files** (20D2; after 15I5). Keep the objects of
  `linkobj` from `sac2c -M`, as `objects` in scan entries and in the
  fingerprint files, and make the format of the builds `2`. Find the C file of
  each object of a needed module or executable, and the include directories of
  each one. Add the three errors of the design to the checks of the graph.
  *Done when:* tests show the objects of a module with `linkobj` in a scan
  entry and in a fingerprint file; an object in a subdirectory; an object
  inside `#ifdef SAC_TARGET_cuda` that counts only for that target; the
  include directories of a module that uses a module with a C file
  indirectly, in the order of the design; the error for an object with neither
  a C file nor the object; no error for an object that exists without a C file,
  or for an absolute path; the error for `..` with a C file; and the error for
  two headers with the same name, which does not count a header in a
  subdirectory.

- [ ] 20I2: **Compiling C files** (20D2; after 20I1, 15I8). Compile the C files
  of each module and executable in its working directory before its own call,
  with `ccmod` or `ccprog`, and pass the include directories with `-Xp -I` to
  these calls and to the calls of the module, of the executable and of
  `knapsac debug`. *Done when:* tests show the calls of the design's example for
  `Twiddle`, `Fft` and `bench`; that the build entry of `Twiddle` holds no
  object and no `.i`; that a C file that two modules name is compiled for each;
  that an executable with `linkobj` is built with `ccprog`; that a C file that
  does not compile fails the build as a failed call does, and leaves no entry;
  that changing a C file of a path dependency builds its module again; and that
  `knapsac debug --command-only` leaves the objects in its directory. A test with
  the installed `sac2c` builds a program that calls a C function through a
  module with a `#pragma header`.

- [ ] 20I3: **Running build scripts** (20D3; after 20I2). Read `build` and
  `build-in` in `[package]`, with their checks. Run the build script of each
  package of which a module or executable is needed, once per build identity,
  before them and as one job of `--jobs`: with the program of its `#!` line or
  `sh`, the command that compiles C as its arguments, the four variables, and
  its working directory. Make script entries in the cache with their
  `.compiled`, and in `target/` the output directory and its fingerprint,
  with the check that the script changed no file of the package. Print the
  `Running` line, the output and the failures of the design, and have
  `knapsac cache list` and `knapsac cache clean` treat script entries as the
  design says. *Done when:* tests show the arguments, the variables and the
  working directory that a script gets, with and without `build-in`, and with
  a `#!` line, without one and without the executable bit; that a script runs
  once for two modules of its package, and not when nothing of the package is
  needed; that a second build runs nothing, also from another project for a
  package in the cache, and that a package in the cache whose modules are
  built in `target/` still uses the script entry; that changing a file of a
  path dependency runs its script again, but changing one of its SaC files
  does not; that a script that writes into the package fails with the error of
  the design; that a failed script, by exit code or by signal, prints its
  command line, directory, variables and output, and leaves no entry and no
  fingerprint; that its output is shown only for the project and its path
  dependencies; the errors for a `build` or `build-in` that is missing, a
  symbolic link or outside the package; and the last use of a script entry in
  `knapsac cache list`, and its removal by `knapsac cache clean`.

- [ ] 20I4: **What build scripts make** (20D3; after 20I3). Find each object
  of a module or executable of a package with a build script in the output
  directory, the C file or next to the SaC file, in that order, and copy one
  from the output into the working directory. Check the objects and headers of
  such a package just before each call, and add the output directory to the
  include directories when it holds a header. *Done when:* tests show that an
  object from the output is copied into the working directory and its C file
  not compiled; that an object only next to the SaC file is left to `sac2c`;
  the error for an object that is nowhere, which names the script, and that it
  fails only that module; the error for `..` with an object in the output;
  that the output directory comes before the directories of the C files in the
  `-Xp -I` of the package's modules and of a program that uses them, only when
  it holds a header; and the error for a header in the output with the same
  name as one next to a C file. A test with the installed `sac2c` builds a
  program that calls a C function from an object that a build script
  compiled with a flag of its own.

- [ ] 20I5: **Libraries of build scripts** (20D4; after 20I4). Pass the output
  directory of each build script that holds a library with `-E` to the calls
  of the modules and executables that need it, and of `knapsac debug`, with
  the check for two libraries with the same name just before each call.
  Record the use of script entries in `.ran` from `knapsac run`, and have
  `knapsac cache list` and `knapsac cache clean` take the last access of
  their shared libraries into account. *Done when:* tests show the
  `-E` of a module of a package with a library, of a module and an executable
  that use it indirectly, in the order of the design and each once, and none
  for a package whose output holds no library or for a call that compiles a C
  file; the error for two libraries `libx.a` and `libx.so` of two packages in
  one call, which fails only that call; a script entry's `.ran` after
  `knapsac run`, and its last use from the last access of a shared library.
  Tests with the installed `sac2c` build and run a program that calls a C
  function through a module with `#pragma linkwith`, once from a static and
  once from a shared library that a build script made, the second also from a
  script entry in the cache.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
