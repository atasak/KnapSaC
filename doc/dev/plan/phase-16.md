# Phase 16: the package index, build scripts and C code

This phase lets dependencies refer to packages by name, through the
[package index](../../design/package-index.md) on the SaC website, and lets a
package compile its own C code before `sac2c` builds it, from C files that it
declares or with a build script, as in Cargo.

The package index: [Phase 10](../done/phase-10.md) designs it, except for the choice
of the HTTPS client, which 16D1 makes. Tests never use the real index or the
network: they give the library a local file, or a fake of the download (10D14).

C code: many SaC modules link against C files or libraries that must be built
first. This part was phase 20, and comes from the user's own review points.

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

- [x] 16D1: **The HTTPS client** (10D7, 3D8). Choose the crate that downloads
  the index, with the behaviour that the
  [design](../../design/package-index.md) asks for, such as conditional
  requests, proxies and TLS, and record the choice in the
  [conventions](../conventions.md). *Done when:* the conventions name the
  crate and why, and 16I1 matches it.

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

- [x] 16D2: **The index, from the design check** (16D1). Change
  [the package index](../../design/package-index.md) as the design check
  decided, and revise 16I1 to match:
  - *The copy's location:* store the URL of the copy in `index/url`, written
    before `etag`. The copy and its `ETag` are used only when the URL matches,
    and are otherwise treated as no copy. With `KNAPSAC_INDEX=https://mirror…`
    the default index's copy is otherwise sent to and replaced by the mirror,
    and used as a fallback for it.
  - *Invalid entries:* an entry with an invalid name or fields is skipped, and
    is an error only when a dependency asks for that name ("the index entry for
    X is invalid"). Only a wrong top-level structure or `version` fails the
    index, so that a name or source that a later KnapSaC allows does not break
    older ones.
  - *Downloading:* the `ETag` is read after `index.lock` is taken; the parsed
    index is kept in memory for the command; the copy is touched on a `304`,
    so that the age in the warning is the time of the last check.
  - *16I1's Done when:* tests for a second URL, invalid entries skipped and an
    error only when one is asked for (instead of `exec` making the index
    invalid), a relative path in `KNAPSAC_INDEX` being an error, and a file
    location that does not touch `<cache>/index/`.
  *Done when:* the design says all of this, and 16I1 matches it.

- [x] 16D3: **C code and build scripts, from the design check** (20D4; after
  15I12). Change the design pages as the design check decided, and revise 20I1
  to 20I5 to match:
  - *When a script entry is needed:* whenever a needed module or executable is
    in the package or uses one of its modules, directly or indirectly, also
    when all of them are up to date; then it is made when it is missing. Add
    script entries to *Everything that is missing is made again* in
    `central-cache.md` and to `--unused-days` of `knapsac cache clean`.
    Otherwise a cleaned script entry is not made again while the package's
    build entries are kept, and dependents fail on `-l` or a header.
  - *The up-to-date rule of `target/`* (R8 of 15I12) covers the output
    directory of a script too: it must exist.
  - *Headers with the same name:* an error within one package, and a warning
    between two packages, whose files the user cannot rename.
  - *Include directories:* also the directory of each SaC file whose `-M`
    result has an object or a library, and of each object left to `sac2c`, so
    that a header in the repository next to a `.o` without a C file is found.
  - *`-iquote`:* pass the include directories with `-Xp -iquote<dir>`, because
    `sac2c` puts `-Xp` before its own include directory, so a package's
    `config.h` or `time.h` would hide `sac2c`'s or the system's. First check
    that `nvcc` accepts it for `cuda`. If not, keep `-I` and refuse a header
    whose name is in `sac2c`'s include directory.
  - *Source entries are read-only:* KnapSaC removes their write permission when
    it makes them, so a build script that writes into the package fails at once
    in the cache too, instead of racing with other targets in a shared entry.
    Cover how `knapsac cache clean` and the making of an entry deal with it.
  - *The output of a script is checked:* after it runs, absolute links, links
    that leave the output, and files that are not regular files, directories
    or links are refused. The last use of a script entry is the last access of
    the regular files named `lib*.so*` or `lib*.dylib` that its top level
    reaches. Say whether the copy of objects and the checks of headers and
    libraries follow links.
  - *Limits of build scripts:* state under *Build scripts* that a script cannot
    make a SaC file or a header that SaC code includes, because it runs after
    `-M`, and that its C files do not get the headers of dependencies, because
    the key of a script entry has no versions of dependencies. Put generated SaC
    code in [unplanned work](../unplanned-work.md).
  - *Messages:* the normal line of a script becomes
    `Building fft 0.3.2 (build.sh)`; `--verbose` also prints its command line
    and variables. A failed script or C file uses the wording of a failed call
    of R16 of 15I12. Define the waiting message for a script entry.
  - *Wording:* the new sentence of R17 of 15I12 in *The working directory*
    keeps build scripts, and "every call that compiles" covers `ccmod` and
    `ccprog`. *`knapsac debug`* passes `-Xp -I` and `-E` in the build's order,
    after the options, and says "the include directories" instead of "of its C
    files". "The directory then holds only these objects" also names the `.i`
    files and subdirectories that `ccmod` leaves.
  - *`file-access.md`:* the paths that KnapSaC checks also include the C file
    and the `-o` of `ccmod` and `ccprog`, the `-Xp -I` and `-E` directories,
    and the source and destination of a copied object.
  - *Glossary:* **Build script** also makes libraries for `linkwith`; add
    *output directory* and *include directories*.
  - *The implementation steps:* make 20I2 "after 15I13", which merges the code
    where 20I2, 20I4 and 20I5 add arguments. Add tests: in 20I1 a header
    warning between packages and a checked-in `.o` and `.h`; in 20I2 one
    checked path; in 20I3 a removed script entry with kept build entries and a
    dependent built again, a removed output directory in `target/`, a script
    that writes into a source entry, two processes that need one script entry,
    the `.compiled` of a script entry when nothing is built, the `Building`
    line and `--verbose`, and a refused link in the output; in 20I4 one checked
    path and the copy of an object for `knapsac debug` and `--command-only`; in
    20I5 a shared library reached through a link that keeps its script entry.
    Put read-only source entries in the step that fits, or a new one.
  *Done when:* the design pages say all of this, and 20I1 to 20I5 match them.

- [x] 16D4: **Libraries in the `-M` result** (16D3). The third include
  directory of a module, the directory of its SaC file, counts "if the `-M`
  result has an object or a library of `linkwith`" (*C files* in
  `building-and-running.md`). But *The module graph* skips the `-l` lines, and
  a scan entry and a fingerprint file keep only `uses` and `objects`, so a
  module whose result comes from either cannot tell whether it has a library.
  Decide how the stored result records it, and change *The module graph*,
  *Fingerprints* and the scan entry in `central-cache.md` to match. *Done
  when:* the design says it, and 20I1 matches it.

- [x] **Design check** (*Procedures* in doc/dev/claude.md).

- [x] 16I1: **Reading the index** (10D7, 3D11, 16D1; after 13I1). Read the index from the
  location that the caller gives: a URL with `https`, or a file. Download it at
  most once per command with a conditional request, keep the parsed index in
  memory for the command, and keep the copy, its URL and its `ETag` in
  `<cache>/index/` under its lock, read after the lock is taken and written in
  that order. Use the copy only for its own URL, touch it on a `304`, and fall
  back to it with a warning, also when a download cannot be read.
  Ignore unknown fields, and skip invalid entries, which are an error only when
  a dependency asks for their name. Put the download behind the trait that the
  [design](../../design/package-index.md#its-location) describes, with the real
  HTTPS client of 16D1 (`ureq` as the
  [conventions](../conventions.md#the-crate) describe it), which refuses to
  run without `real-directories`, and a
  fake in `knapsac::testing` that returns scripted responses and records each
  request. Define the URL in one place, and use `KNAPSAC_INDEX` in the program:
  without `real-directories` it must be a file, and a missing one or a URL is
  an error when a command needs the index. Add `index_connect_timeout` and
  `index_timeout` to the settings file of 15I4, which the program passes to
  the client. *Done when:* tests, all without the
  network, show the design's
  example being read, an unknown field being ignored, invalid entries (one
  called `exec`, one without `git`) being skipped and giving their error only
  when their name is asked for, an invalid index and one
  with another `version` giving their errors, a missing index without a copy
  giving an error, the copy being used with a warning when the server cannot be
  reached, an unchanged index not being downloaded again because the fake got
  the copy's `ETag` in `If-None-Match`, at most one request per command, a new
  index replacing the copy, then `url`, then its `ETag`, a `304` touching the
  copy, a second URL sending no `ETag`, not falling back to the first URL's
  copy and replacing it, a response without an `ETag`
  removing `etag`, an invalid download leaving the copy and its `ETag`
  unchanged and using the copy with a warning, the real client refusing to run
  in a test, the timeouts' defaults, values from the settings file and a
  timeout of 0 being refused, a file location that neither reads nor writes
  `<cache>/index/`, a relative path in `KNAPSAC_INDEX` being an error, and the
  program without `KNAPSAC_INDEX`, or with a URL in it,
  giving its error only for a command that needs the index.
- [x] 16I2: **Dependencies from the index** (10D7; after 16I1, 14I3). Find a
  package's repository through the index, only when the command needs it.
  Write the index's URL to the lock file, and follow a moved repository as the
  design describes. *Done when:* tests show the error for a package that the
  index does not list; that a package from the index and a Git dependency on
  the same URL are one source, and one on another URL gives the design's first
  example of [another source](../../design/versions-and-lock-file.md#another-source);
  that a build whose versions are all in the cache
  does not read the index; that a new URL in the index is written to the lock
  file with the design's message when the locked tag points to the locked
  commit; that it gives the moved-tag error when the tag does not; and that
  `--locked` fails on a new URL with the design's error, which suggests
  `knapsac update <name>`, and that this command then writes the new URL.
- [x] 16I3: **Read-only source entries** (16D3). Remove the write permission
  of every file and directory of a source entry when it is made, of its
  directory just after the rename, as *Making an entry* in
  `central-cache.md` says. Give the owner write permission on the directories
  back, without following links, wherever KnapSaC removes a path in `tmp/` or
  an entry: step 4 of making an entry, after a failure, and in
  `knapsac cache clean`. *Done when:* tests show that no file or directory of
  a new source entry can be written; that `knapsac cache clean --all` and
  `--unused-days` remove a source entry; that a leftover read-only
  `tmp/<entry>` is removed before the entry is made again; that a failed
  download leaves nothing in `tmp/`; and that giving write permission back
  does not follow a symbolic link out of the entry.

- [x] 20I1: **Finding C files** (20D2, 16D4; after 15I5). Keep the objects of
  `linkobj` and the libraries of `linkwith` from `sac2c -M`, as `objects` and
  `libraries` in scan entries and in the fingerprint files, and make the format of the builds `2`. Find the C file of
  each object of a needed module or executable, and the include directories of
  each one: those of the C files, of the objects left to `sac2c`, and of the
  SaC files whose `-M` result has an object or a library. Add the errors of the
  design to the checks of the graph, the warning for two headers with the same
  name in two packages, and the error for a header with the name of one in
  `sac2c`'s include directories, from `SACINCLUDES` of `sac2c -prsc`, with the
  listing that `file-access.md` allows. *Done when:* tests show the objects of
  a module with `linkobj` and the libraries of one with `linkwith` in a scan
  entry and in a fingerprint file; an object
  in a subdirectory; an object inside `#ifdef SAC_TARGET_cuda` that counts only
  for that target; the include directories of a module that uses a module with
  a C file indirectly, in the order of the design; the directory of a
  checked-in `.o` and `.h` next to the SaC file as an include directory, and
  that of a SaC file with only `linkwith`, also when its `-M` result comes
  from a scan entry or a fingerprint file; the error for an object with
  neither a C file nor the object; no error for an object that exists without
  a C file, or for an absolute path; the error for `..` with a C file; the
  error for two headers with the same name in one package, which does not
  count a header in a subdirectory, and the warning for two in two packages;
  and the error for a header `sac.h` when the stand-in's `SACINCLUDES` names
  a directory with one.

- [x] 20I2: **Compiling C files** (20D2; after 20I1, 15I13). Compile the C
  files of each module and executable in its working directory before its own
  call, with `ccmod` or `ccprog`, and pass the include directories with
  `-Xp -I` to these calls and to the calls of the module, of the executable
  and of `knapsac debug`, after the options, through the helper for the
  arguments of 15I13 (`sac2c/arguments.rs`), which 20I4 and 20I5 extend too.
  Check the C file and the `-o` of each call, and the `-Xp -I` directories, as
  `file-access.md` says. *Done when:* tests show the calls of the design's example for
  `Twiddle`, `Fft` and `bench`; that the build entry of `Twiddle` holds no
  object and no `.i`; that a C file that two modules name is compiled for each;
  that an executable with `linkobj` is built with `ccprog`; that a C file that
  does not compile fails the build as a failed call does, and leaves no entry;
  that changing a C file of a path dependency builds its module again; and that
  `knapsac debug --command-only` leaves the objects in its directory, and
  `knapsac debug` passes `-Xp -I` after the options of the command line; and
  that a call that compiles a C file with a path outside the test directory
  is refused before `sac2c` runs. A test with
  the installed `sac2c` builds a program that calls a C function through a
  module with a `#pragma header`.

- [x] 20I3: **Running build scripts** (20D3, 16D3; after 20I2, 16I3). Read
  `build` and `build-in` in `[package]`, with their checks. A package's script
  output is needed when a needed module or executable is in the package or
  uses one of its modules, directly or indirectly, also when all are up to
  date. Run the script when its output is missing, once per build identity,
  before the package's modules and as one job of `--jobs`: with the program of
  its `#!` line or `sh`, the command that compiles C as its arguments, the four
  variables, and its working directory. Make script entries in the cache with
  their `.compiled` and the design's waiting message, and in `target/` the
  output directory and its fingerprint, which counts only while the directory
  exists, with the check that the script changed no file of the package.
  Check the output for links and other files as the design says. Print the
  `Building` line, with `--verbose` the command line and variables, the output
  and the failures of the design, and have `knapsac cache list` and
  `knapsac cache clean` treat script entries as the design says, with
  `--unused-days` and the warning. Check the paths that a script gets, as
  `file-access.md` says. *Done when:* tests show the arguments, the variables and the
  working directory that a script gets, with and without `build-in`, and with
  a `#!` line, without one and without the executable bit; that a script runs
  once for two modules of its package, and not when nothing of the package is
  needed; that a second build runs nothing, also from another project for a
  package in the cache, and that a package in the cache whose modules are
  built in `target/` still uses the script entry; that changing a file of a
  path dependency runs its script again, but changing one of its SaC files
  does not; that a removed script entry is made again while the package's
  build entries are kept, and a dependent that uses them is built again with
  it; that a removed output directory in `target/` runs the script again;
  that a script that writes into the package fails with the error of the
  design in `target/`, and fails on the read-only source entry in the cache;
  that two processes that need one script entry run the script once, and the
  second prints the waiting message; that a build that compiles nothing sets
  the script entry's `.compiled`; the `Building` line, and the command line
  and variables with `--verbose`; that a failed script, by exit code or by
  signal, prints its command line, directory, variables and output, with the
  error worded as for a failed call, and leaves no entry and no fingerprint;
  that an absolute link in the output fails the script and leaves no entry;
  that its output is shown only for the project and its path dependencies;
  the errors for a `build` or `build-in` that is missing, a symbolic link or
  outside the package; and the last use of a script entry in
  `knapsac cache list`, its removal by `knapsac cache clean --unused-days`,
  and the warning that counts it.
  The step is split into three parts, because it is too large for one
  session:
  - [x] 16I4: **Reading build scripts** (20D3; after 20I2). Read `build` and
    `build-in` in `[package]`, with their checks in `KnapSaC.toml` and on
    disk. *Done when:* tests show both fields read, and the errors for a
    `build` or `build-in` that is missing, a symbolic link or outside the
    package, for a `build-in` without `build`, a `build` that is not a
    regular file, and a `build-in` that is not a directory or takes in
    `target/` or `.git/`.
  - [x] 16I5: **Running build scripts in `target/`** (20D3, 16D3; after
    16I4). Everything of 20I3 except script entries in the cache: when a
    script's output is needed and runs, as one job of `--jobs`, its program,
    arguments, variables and working directory, the output directory in
    `target/` and its fingerprint, the check that the script changed no file
    of the package, the check of the output, the `Building` line,
    `--verbose`, its output and failures, and the checked paths. *Done
    when:* the tests of 20I3 pass that do not need a script entry.
  - [x] 16I6: **Script entries in the cache** (20D3, 16D3; after 16I5,
    16I3). The rest of 20I3: script entries with their `.compiled` and
    waiting message, also for a package in the cache whose modules are
    built in `target/`, and script entries in `knapsac cache list` and
    `knapsac cache clean`, with `--unused-days` and the warning. *Done
    when:* the other tests of 20I3 pass.

- [x] 20I4: **What build scripts make** (20D3; after 20I3). Find each object
  of a module or executable of a package with a build script in the output
  directory, the C file or next to the SaC file, in that order, and copy one
  from the output into the working directory, following a link, with the
  check of its source and destination. Check the objects and headers of
  such a package just before each call, and add the output directory to the
  include directories when it holds a header, also through a link. *Done
  when:* tests show that an object from the output is copied into the working
  directory and its C file not compiled; that a copied object that is a link
  in the output becomes a regular file; that `knapsac debug` and
  `knapsac debug --command-only` copy the object into the unit's directory;
  that a copy whose destination is outside the test directory is refused; that an object only next to the SaC file is left to `sac2c`;
  the error for an object that is nowhere, which names the script, and that it
  fails only that module; the error for `..` with an object in the output;
  that the output directory comes before the directories of the C files in the
  `-Xp -I` of the package's modules and of a program that uses them, only when
  it holds a header; and the error for a header in the output with the same
  name as one next to a C file. A test with the installed `sac2c` builds a
  program that calls a C function from an object that a build script
  compiled with a flag of its own.

- [x] 20I5: **Libraries of build scripts** (20D4; after 20I4). Pass the output
  directory of each build script that holds a library with `-E` to the calls
  of the modules and executables that need it, and of `knapsac debug`, with
  the check for two libraries with the same name just before each call, which
  counts a link to a regular file. Check the `-E` directories as
  `file-access.md` says.
  Record the use of script entries in `.ran` from `knapsac run`, and have
  `knapsac cache list` and `knapsac cache clean` take the last access of
  their shared libraries into account. *Done when:* tests show the
  `-E` of a module of a package with a library, of a module and an executable
  that use it indirectly, in the order of the design and each once, and none
  for a package whose output holds no library or for a call that compiles a C
  file; the error for two libraries `libx.a` and `libx.so` of two packages in
  one call, which fails only that call; a script entry's `.ran` after
  `knapsac run`, and its last use from the last access of a shared library,
  also of one that the top level reaches through a link such as
  `libx.so -> libx.so.1`, which keeps the entry from
  `knapsac cache clean --unused-days`.
  Tests with the installed `sac2c` build and run a program that calls a C
  function through a module with `#pragma linkwith`, once from a static and
  once from a shared library that a build script made, the second also from a
  script entry in the cache.

- [x] **Full review** (*Procedures* in doc/dev/claude.md).

- [x] 16I11: **A `sac2c` for the AI** (stands alone; from *Manual code
  review*). The tests whose names start with `with_the_real_sac2c` need a
  `sac2c` in `PATH`, and so far only the user could run them. The local build
  in `/home/niek/sac/sac2c/build_p/` fails inside the sandbox with `System
  failed to create temporary directory`, because its `sac2crc` sets `TMPDIR`
  to `/tmp` (`setup/sac2crc.pre.in:404`), where the sandbox allows no writing.
  The tests also need `sac2c`'s standard library, which is not built here
  yet. Find how this `sac2c` runs inside the sandbox without changing the
  sandbox's settings, for example with a temporary directory of `sac2c` in
  `$TMPDIR`, and build or find its standard library. Write in *Tests* in
  `doc/dev/claude.md` how the AI runs these tests, and add the run to
  [all checks](../procedures/all-checks.md) if it is reliable. If it needs a
  change to the sandbox's settings or to files outside the working
  directories, ask the user, who decides. *Done when:* the AI runs
  `cargo test --test build with_the_real_sac2c` inside the sandbox and the
  tests reach `sac2c` (the 5 known failures of R2 may stay until 16I9), and
  the work instructions say how.

- [x] 16D5: **The design after the full review** (16D3, 16D4). Write the
  decisions of the full review into the design: the checks of a unit's own
  objects come before the build unless its own package has a build script,
  and only the header checks wait for a script's output, and only when it adds
  headers (R9, *C files* in `building-and-running.md`); `url` is removed with
  `etag` before the copy of another URL is written (R3); an index read from a
  URL may name only remote repositories, `https`, `ssh` and `git`, and one
  from a file also local ones (R11); a change of a URL's spelling is not a
  move (R14), all in `package-index.md`; the index lock's waiting message
  there, and `libraries` in the glossary's **scan entry** and in the layout of
  `central-cache.md` (R8). *Done when:* the pages say this, and the user
  approved them.

- [x] 16I7: **`ureq` 3.6.0** (16D1). Update `ureq` to 3.6.0 with its default
  provider `aws-lc-rs`, with the other updates of `cargo update` (R1). Say
  in *The crate* in `conventions.md` that it compiles the C library AWS-LC,
  why that is accepted unlike the crate `curl` (post-quantum key exchange,
  the crate's default), and what building it needs. *Done when:* `Cargo.lock`
  has `ureq` 3.6.0, the conventions say this, and all checks pass, with the
  test of the real client refusing to run, and apart from the six failing
  tests with the real `sac2c`, which 16I9 fixes.

- [x] 16I8: **Fixes to the index** (16D5; after 16I7). Remove `url` with
  `etag` before writing the copy of another URL (R3). Refuse `file://` URLs
  and paths in an index read from a URL (R11). Compare normalized URLs in
  `print_changes`, and write the index's spelling without `Moving`, or with
  `--locked` keep the lock file's (R14). Test the index lock's waiting
  message (R8).
  *Done when:* tests show an `index.toml` of another URL with its old `url`
  not being used as the fallback, an index from a URL with a local entry
  giving an error only when its name is asked for, the same entry accepted
  from a file location, the index lock's waiting message, and a URL that
  differs only by `.git` rewriting the lock file without `Moving`, and with
  `--locked` leaving it unchanged without an error.

- [ ] 16I12: **`sac2c` and its standard library from `vendor/`** (after
  16I11). Build `sac2c` from the submodule `vendor/sac2c`, and with it the
  standard library from `vendor/stdlib`, into `target/` (for example
  `target/sac/`). `dev/scripts/with_sac2c.sh` uses these builds by default
  and builds them first when they are missing, so that `cargo clean` only
  costs time. `KNAPSAC_SAC2C_BUILD` and `KNAPSAC_STDLIB_BUILD` still name
  other builds, such as `/home/niek/sac/sac2c/build_p/`. The standard
  library's build writes `~/.sac2crc`, outside the working directories: find
  how to keep it inside them, for example with `HOME` in `$TMPDIR` or a CMake
  option, and ask the user if that is not possible. Update *Tests* in
  `doc/dev/claude.md`, and say in [all checks](../procedures/all-checks.md)
  that the first run builds them. `vendor/integrationtests` is phase 22's.
  *Done when:* without these builds in `target/`,
  `dev/scripts/with_sac2c.sh cargo test with_the_real_sac2c` builds them
  inside the sandbox and the tests reach `sac2c`, with only the six known
  failures that 16I9 fixes, and nothing outside the working directories is
  written.

  *Note:* the script and the documents are done and committed. Left: check
  the *Done when*. The first build from `vendor/` ran in the background:
  `sac2c` in `target/sac/sac2c` was built inside the sandbox, with the files
  for `~/.sac2crc` in `target/sac/home/.sac2crc`; the standard library in
  `target/sac/stdlib` was still building, with the tests after it, in
  `target/claude/implement/16I12-run2.log`. The user stopped it at 72%: the
  first build is not needed yet, and runs later, overnight, probably in
  phase 22, where this step moves. Until then, `all_checks.py` gives the
  real `sac2c` tests the user's local builds through `KNAPSAC_SAC2C_BUILD`
  and `KNAPSAC_STDLIB_BUILD`; this step removes that. Left: run
  `dev/scripts/with_sac2c.sh cargo test --no-fail-fast with_the_real_sac2c`
  in the background, check that it has only the known failures, fix the
  script if the build fails, and tick the step. No decisions are open.

- [ ] 16I9: **Fixes to C files and build scripts** (16D5; after 20I5). Check
  a unit's own objects before the build, and only its headers before its
  call when a script's output adds headers (R9). Match only `NotFound` in
  `files_in`, and report a link loop in a script's output as `ScriptOutput`
  (R5). Give write permission back before removing a script's working and
  output directory in `target/`, with the function of 16I3 (R13). Name script
  entries in the help of `cache clean --unused-days` (R6), and `-E` in the
  doc comments of `compile.rs` and `debug.rs` (R7). Check whole arguments in
  `the_options_go_only_to_the_unit_s_call` (R10). Correct the SaC and C code
  of the five tests with the installed `sac2c` in `tests/build.rs`: `long`
  for SaC's `int` in `twice.h`, and the import of `-` in `bench.sac` (R2).
  In the test with the real `sac2c` in `tests/run.rs`, `bench.sac` uses all
  of `Array`, whose `one` clashes with `Utils`'s (found in 16I11): import
  only `+` from `Array`.
  *Done when:* tests show a missing object of a package without a script that
  uses one with a script failing before anything is compiled; a header clash
  with a script's output failing just before the call, and a warning found
  before the build not printed again then; a loop giving the
  design's message; a script that leaves a read-only directory being run
  again; the help text; and the tests with the real `sac2c` in all checks
  passing, or a step for each failure.

- [ ] 16I10: **Refactoring after the full review** (after 16I9). Remove the
  unreachable `NONE` fallback in `c_files_for`, move the building of the jobs
  out of `build_all` into its own function, write `result?` once in
  `script.rs`, and give the file of
  `two_processes_that_need_one_script_entry_run_its_script_once` through a
  variable of its own instead of `../../../../go` (R15). *Done when:* the
  tests pass unchanged, apart from that test's script.

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
