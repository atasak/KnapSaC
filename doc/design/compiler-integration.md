# Compiler integration

This page describes how any compiler or interpreter can work with KnapSaC. The
version for SaC is in
[SaC compiler integration](sac-compiler-integration.md). SaC is the only language
to which the thesis applies KnapSaC (§13.4).

## What "language-agnostic" means

A language should not have to change its **syntax or parser** to use KnapSaC. The
parts of its compiler or interpreter that handle modules and linking may need to
change (thesis §6.1.3, §7.3). KnapSaC does not promise effortless integration.

The toolchain calls KnapSaC, so KnapSaC should not need to know the details of
each language. The thesis recognizes that this may not be fully possible. It
asks the implementation to be as generic as it can (§6.1.3).

KnapSaC also calls the toolchain, when it builds a package. For that, it needs
only the compiler command and output option in the
[`language` fields](packages-and-versioning.md#building-modules).

In the thesis, KnapSaC gets that information from the `language` fields alone.
Phase 5 decides whether they are still needed with the backends below.

## Backends

KnapSaC has a plugin system for languages, which the thesis does not have. It
has three parts:

| Part | Contents |
|---|---|
| Core crate | The core operations. It does not depend on any language. |
| Command package | The command-line program |
| Backend | A plugin that handles the compiler interface for one language. The first one is for SaC. |

Changes to how `sac2c` finds, loads and links modules stay in `sac2c`.

**Backends implement a Rust trait, and the program can load them as dynamic
libraries.** Rust has no stable binary interface, so using the trait directly
between a program and a library that were built separately is unsafe. Between
them, there is therefore a stable interface:

- **A shared layer connects the trait to the stable interface** on both sides.
  The core only sees the trait, so tests can use a backend that is compiled in.
- **KnapSaC checks the version of the interface** before it makes any other call
  to the library, in a way that is always safe.
- **Only data with a stable format goes across.** Each side frees its own memory.
  Errors are returned as data, and Rust panics never go across.
- **KnapSaC only loads backends from a location that the user has set up.** It
  never loads one from a downloaded package, or just because it is in the current
  directory. A backend has the same permissions as KnapSaC, and a crash in one
  can also crash KnapSaC.

Step 3D8 chooses between our own C interface and an existing Rust crate for this.
First, the SaC backend is compiled in. This tests the trait before the stable
interface is fixed. Which calls backends handle is
[still open](#gaps-and-contradictions).

## Requirements for the toolchain

The design assumes the following (§7.3, p. 37):

1. **Modules are source files.** The path to the file identifies a standalone
   module.
2. **Build artifacts have an output location.** When a module is compiled, its
   artifacts go to a location. One directory path must be enough for the compiler
   to find the artifacts it needs.
3. **The compiler can specify that location.**
4. **The toolchain can communicate with its system.** The thesis gives
   command-line tools, C libraries and web APIs as possible ways. KnapSaC
   provides a command-line tool on top of a Rust library (ch. 10). The thesis
   does not describe a C library or web API for KnapSaC, or explain why it chose
   a command-line tool.

## Who does what

| Task | Responsible |
|---|---|
| Parse source code and find the names of required modules | Compiler |
| Register the file being compiled, and whether it is a module or executable | Compiler, through KnapSaC |
| Remember dependencies and find their output locations | KnapSaC |
| Find modules that KnapSaC does not know | The compiler's fallback mechanism |
| Choose between candidates | Developer |
| Check, load and link libraries | Compiler and linker |
| Create, publish, upload and download packages | User, with KnapSaC |

The compiler only needs to know how the source code refers to a dependency. The
thesis gives `A`, `X::F` and `github.com/user/package::A` as examples. KnapSaC
should decide which module is meant and hide most of the differences between the
[kinds of module](concepts-and-terminology.md#kinds-of-module) (§7.3).

KnapSaC should be as invisible as the user wants. Ideally, the compiler does all
the communication, and the developer only has to act when a choice is needed. A
compiler probably cannot hide everything, such as working with packages, so
users also need direct access (§7.2).

## Integration steps

This list generalizes the SaC procedure in chapter 10. The thesis does not give
it as a separate protocol.

1. **Register the file.** Make sure the file is registered before resolving its
   dependencies. Once its type is known, mark it as a module if needed.
2. **Resolve each module name** with the
   [resolution procedure](dependency-resolution.md#resolving-a-module-name). This
   uses stored choices and asks the developer only when necessary.
3. **Load the artifacts** from the output location, and keep that location for
   linking.
4. **Link exactly the resolved libraries.** Searching directories by name is not
   enough, because the linker might choose a different library (§10.3.2).

For SaC, all calls to KnapSaC are skipped if it is not installed. An updated
compiler therefore still works without KnapSaC (ch. 10, p. 50).

A compiler that knows the type of a file before registering it would not need a
separate step to mark modules. The thesis describes `mark-as-module` as specific
to SaC, and suggests that other such details may have found their way into
KnapSaC (§13.4).

## Platforms

Cross-platform support is considered worthwhile (§6.2.3). The thesis says that
both the library and the command-line tool support Linux and macOS (ch. 10).

## Gaps and contradictions

- **Loading backends.** It is not decided whether the stable interface uses our
  own C interface or an existing Rust crate, or how KnapSaC finds and chooses a
  backend.
- **Calls that backends handle.** Do they only handle KnapSaC's calls to a
  compiler, or also a compiler's calls to KnapSaC? This stays open until there is
  a good reason to choose. Until then, do not make other parts of the design
  depend on the answer.
- **Qualified names.** §7.3 says that KnapSaC should resolve names such as `X::F`
  and `github.com/user/package::A`. The commands do not define how to parse such
  names. The examples look up plain module identifiers.
- **Interpreted languages.** Interpreters are included in §6.1.3, but the
  assumptions in §7.3 rely on build artifacts and output locations. The thesis
  does not explain how this would work without artifacts.
- **Several artifacts and build settings.** Each module has one output location.
  The thesis does not cover different artifacts for different platforms,
  compiler versions or build settings.
- **No machine-readable interface.** Apart from the `has` exit codes, the thesis
  does not specify an interface for compilers. The consequences for prompts are
  in [Dependency resolution](dependency-resolution.md#gaps-and-contradictions).
