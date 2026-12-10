# Code conventions

These rules apply to **new and changed code**. Existing code does not follow all
of them yet. It is changed when a planned step touches it, not separately.
Reviews check new and changed code against this page.

## The crate

- **KnapSaC is one package, `knapsac`, at the root of the repository**, without
  a workspace. It has a library, `src/lib.rs`, and the program, `src/main.rs`,
  which both have the name `knapsac`, and uses edition 2024. Its
  `rust-version` is 1.100, the current Rust version when it was last raised.
  It must be at least 1.89, because the locks of the
  [central cache](../design/central-cache.md#using-the-cache-at-the-same-time)
  use `File::lock` and `File::lock_shared`. The program only
  reads the command line and the environment, calls the library, and prints the
  results and errors. Everything else is in the library.
- **`build.rs` and `vendor/sac2c/`**, the Git submodule with `sac2c`'s source
  code, make the [table of `sac2c`'s options](../design/sac2c-options.md#the-table).
  The other files for it are in `build/`: KnapSaC's own `getoptions.h`, the
  classes in `sac2c-options.rs`, and `table.rs` with the functions of
  `build.rs` that only work on text. The library takes in `table.rs` for its
  tests only, as the private module `build_table`, so that `cargo test` runs
  the tests in `build/table_test.rs`. The table itself is the module
  `knapsac::sac2c::options`.
- **The module `knapsac::testing` holds `TestDir`** and the other help for
  tests. It only exists without the feature `real-directories`, so builds for
  real use do not contain it. It is part of the library rather than a separate
  crate, because a separate crate would need `knapsac` as a dependency. Cargo
  would then build `knapsac` twice for its unit tests, each copy with its own
  [set of test directories](../design/file-access.md#the-test-directories), and
  `TestDir` would fill the wrong one.
- **`KnapSaC.toml` and `KnapSaC.lock` are read and written with `toml_edit`**,
  without `serde`. `toml_edit::Document::parse` keeps the position of every
  key and value, and KnapSaC walks the document itself, so that every error
  has KnapSaC's own wording, with the line and the field. The same crate keeps
  comments and layout when a file is changed, which commands such as `add` and
  `remove` need (see [phase 18](plan/phase-18.md)).
  `KnapSaC.lock` has a fixed layout, so it is written as plain text, in which
  `toml_edit` only writes each string, quoted and escaped.
- **The keys of the central cache use SHA-256 from `sha2`**, without its
  default features.
- **Versions are chosen with `pubgrub`**, the Rust implementation of PubGrub
  that uv uses and that is meant to replace Cargo's resolver. It gives a
  conflict as a `DerivationTree`, the chain of reasons that the
  [conflict reports](../design/versions-and-lock-file.md#conflicts) need.
  `resolvo`, a SAT solver, was not chosen, because its reports have their own
  form, which is harder to turn into the design's. It is used like this:
    - **A package is its name and its source.** Versions are
      `semver::Version`, and sets of versions are `Ranges<semver::Version>`.
    - **A package without versions has one, `0.0.0`,** which is never
      printed: the project, a path dependency and a Git dependency with
      `branch` or `rev`. Every requirement on such a package is the full set.
    - **`get_dependencies` applies the project's sources.** A dependency on a
      name that the project declares becomes a dependency on the project's
      package for that name, and one on the project's own name a dependency on
      the project. The requirement is converted with the versions of that
      source; for a source without versions, it is the full set, and
      `get_dependencies` records the unchecked requirement with the depending
      package and version. After a successful choice, KnapSaC prints the
      warnings of the records whose package and version are in the result.
    - **A requirement becomes the set of the package's known versions that
      `VersionReq::matches` accepts**, so that pre-releases follow `semver`'s
      rule exactly, which intervals cannot express. So the versions of a
      dependency are listed before its requirement is converted.
    - **`choose_version` goes through the known versions in the set**, the
      locked version first if it is in the set, then from the highest down. It
      reads the manifest entry of each one, skips a version that is not valid
      with its warning, and returns an error for two tags of one version on
      different commits. `pubgrub` never sees a skipped version. Skipped
      versions are remembered for the whole command, so that each tag is
      warned about once, and so that printed ranges leave them out. With
      `knapsac update <name>`, the set of every other locked package is only
      its locked version.
    - **An empty set** after converting a requirement, or one whose versions
      were all skipped, gives the error for a requirement that
      [no known version fits](../design/versions-and-lock-file.md#no-known-version-fits),
      which the walk of the tree recognizes as a requirement on a set without
      versions that `pubgrub` could try.
    - **KnapSaC writes the reports itself.** It calls `collapse_no_versions`
      and walks the tree, instead of using `DefaultStringReporter`. The text of
      each requirement comes from a table that `get_dependencies` fills, and a
      set of versions on the depending side is printed from the known versions
      in it, such as `1.2.0 to 1.4.1`.
    - **Two sources for one name are found after choosing**, by two packages
      with the same name in the result, as described in
      [where a package comes from](../design/versions-and-lock-file.md#where-a-package-comes-from).
- **The [package index](../design/package-index.md#downloading-it) is
  downloaded with `ureq` 3**, without its default features, with `rustls` and
  `platform-verifier`. It is the only download over HTTP: Git downloads
  through the `git` program. Its feature `rustls` uses `rustls` with its
  default provider of cryptography, `aws-lc-rs`, which compiles the C
  library AWS-LC into the program. This C library is accepted, unlike the
  crate `curl`, because it gives the post-quantum key exchange that is the
  default of `rustls`, which the provider `ring` does not have, and because
  it is built from source and linked statically, so the program does not
  depend on a library installed on the system. On Linux and macOS, building
  it only needs a C compiler, which the table of `sac2c`'s options already
  needs for `cc`. On other systems, AWS-LC's build may also need CMake or
  NASM. It is used like this:
    - **One `ureq::Agent`** for the command, built with
      `RootCerts::PlatformVerifier`, so that certificates are checked against
      the system's store, as `git` and `curl` do. Networks that inspect TLS
      with their own authority install it there. The roots of Mozilla built
      into the program, `ureq`'s default, would fail on them.
    - **The proxy comes from the environment**, which `ureq` reads by default:
      `HTTPS_PROXY`, `ALL_PROXY` and `NO_PROXY`.
    - **`https_only` is on**, so a redirect to `http://` is an error. `ureq`
      follows at most 10 redirects, and reads a body of at most 10 MB.
    - **The timeouts** are `index_connect_timeout` for the connection and
      `index_timeout` for the whole request, from the
      [settings file](../design/building-and-running.md#the-settings-file). A
      timeout means that the server could not be reached.
    - **`If-None-Match` and `ETag`** are set and read as headers. A `304`
      means that the file has not changed, another `2xx` that the body is the
      new file. Every other answer, and every error of `ureq`, is the error
      result of the trait, with the status or `ureq`'s message.
  Not chosen: `reqwest`, whose blocking client brings in an async runtime for
  one request; the crate `curl`, which needs the C library `libcurl`; and
  running the `curl` program, whose errors and behaviour depend on the
  installed version. A synchronous client is enough, because there is one
  request per command. Many requests could still run in parallel in threads
  that share the agent.
- **Signals use `libc`**, only on Unix: the names of signals, whose numbers
  differ between systems, and the handler that keeps `knapsac run` waiting
  for its program on Ctrl-C (see
  [exit codes](../design/command-line-interface.md#exit-codes)). The handler
  does nothing, but is set with `sigaction`, because a signal that is ignored
  stays ignored in the program that KnapSaC starts. Not chosen: `ctrlc`,
  which starts a thread and brings in `nix`, and still needs the names.
- **`knapsac::testing` adds no dependencies.** `TestDir` makes its directory
  with `std`, and runs `git` with the same code as the rest of KnapSaC. A
  library that only tests use, such as `proptest`, is a development dependency.

## The modules

- **The library's modules are grouped into layers**, each a directory in
  `src/` with its own `mod.rs`, or a single file for a small one. A layer only
  uses the layers before it, in this order:
    1. `output`: the messages of every command.
    2. `file_access`: [restricted file access](../design/file-access.md), with
       `file_access::git` for the environment of `git`, the check of a remote
       and the limits of the search for a repository, and the guard against
       the feature in a test build.
    3. `manifest`: reading and writing `KnapSaC.toml` and `KnapSaC.lock`, and
       the identifiers and Git URLs in them.
    4. `git`: [running `git`](../design/central-cache.md#talking-to-git),
       with its own error, for the URLs that `manifest` checks. The cache, the
       index and building use it.
    5. `project`: finding the project, its path dependencies
       (`project::dependency`), and the modules of its packages
       (`project::library`).
    6. The areas, each with its own module, in this order too: `sac2c` and
       `cache`, which do not use each other; then `index`, the
       [package index](../design/package-index.md), which keeps its copy in
       the cache; then `resolution`, which uses these; then building,
       `build`, which uses all of them. A new area takes its place in this
       order when it is designed.
    7. `settings`: the [settings file](../design/building-and-running.md#the-settings-file),
       which holds values for the areas, such as a target.
    8. `commands`: one module for each command, such as `commands::init`.
    9. The program, `src/main.rs`, with `src/main_context.rs`, which holds
       what its commands get from the global options, the settings and the
       environment.
- **`testing` is outside the layers.** It holds the help for tests, which may
  use every layer. No other module uses it, except in tests.
- **Every item has one path.** A module does not re-export the items of
  another, so `knapsac::manifest::configuration::Configuration` is not also
  `knapsac::Configuration`. A helper that only one layer needs is private to
  it. One that a later layer needs too is visible only in the crate, such as
  `manifest`'s `toml_reading`, which `settings` also uses.

## Formatting and warnings

- Code is formatted with `rustfmt`.
- Clippy gives no warnings.

## Errors

- **Expected errors never cause a panic.** Examples are a missing or invalid
  file, a path outside a package, and a failed `git` or compiler command. The
  library returns these errors, and the program reports them and exits with a
  code other than 0. `unwrap` and `expect` are only for cases that would be a
  bug in KnapSaC.
- **Errors keep their cause**, and name the file, module or command involved. For
  example, missing permissions are not reported as a missing file.
- **Check the result of every external command**, not only whether it started.
- **The library's errors are typed.** Each area, such as the configuration
  file, the lock file, the cache, Git, the index, building and
  [file access](../design/file-access.md), has its own error enum, written with
  `thiserror`. The enum `knapsac::Error` contains them all. A variant keeps the
  error that caused it as its `source`, so that tests can check for a specific
  error.
- **The program turns an error into the
  [form of the design](../design/command-line-interface.md#errors-and-warnings)**:
  the `error:` line, the details and the causes, and the
  [exit code](../design/command-line-interface.md#exit-codes). It does not use
  `anyhow` or a similar library, which would hide which error it was.

## Files and data

- **Check everything before changing anything.** An operation that fails does
  not report success or leave the cache or a project half-changed.
- **Never overwrite a file that KnapSaC does not recognize as its own.**
- **Code receives the location of the cache from its caller.** Library code
  never chooses a path in the home directory itself. Only the program reads
  `KNAPSAC_HOME` and the other environment variables.

## Types

- **Use a separate type for each kind of identifier**, such as package and
  module identifiers, instead of a plain `String`. This prevents them from being
  mixed up.

## Tests

- **Tests of `foo.rs` are in `foo_test.rs`** next to it. The parent module
  declares them with `#[cfg(test)] mod foo_test;`. The tests of a directory's
  `foo/mod.rs` are in `foo/foo_test.rs`, which `mod.rs` declares. They use the
  module's non-private interface. Do not split a test file by topic.
- **Tests of the program are in `tests/`**, one file for each command.
  Behaviour of every call, such as the help and file access, has its own file
  there too. They run
  the program that Cargo built (`CARGO_BIN_EXE_knapsac`), with
  `KNAPSAC_TEST_DIR` set to the test's `TestDir`.
- **Each test uses its own `TestDir`**, also in documentation tests. It is a
  new temporary directory outside every repository, which is added to the
  [set of test directories](../design/file-access.md#the-test-directories).
  Tests never use fixed names in a shared directory. They do not depend on
  other tests or on their order.
- **Documentation examples that use `TestDir` show its import**,
  `use knapsac::testing::TestDir;`, instead of hiding it with `#`. A reader
  then sees that it is not part of the library for real use.
- **Tests do not use the network, the user's cache, settings or index, or the
  user's Git configuration.** They give every location explicitly, inside their
  `TestDir`. Git tests use repositories in the `TestDir`, also as remotes, which
  `TestDir` makes with the `git` program, without the user's configuration.
  Before each operation that uses a repository, they check that Git finds the
  intended repository root, or none if there should be no repository.
- **A test for an error checks for that specific error.** A failure during setup
  must not make the test pass.
- **Use property tests where a rule holds for many inputs.** Examples are writing
  and reading a lock file without changes, and never panicking on an invalid
  file. Keep unit tests for important examples. Add a
  unit test for each failure that a property test finds.
- **Property tests use `proptest`**, with its regression files turned off
  (`failure_persistence: None`), so that it writes nothing into the source
  tree. The unit test for each failure replaces them. Each `proptest!` block
  starts with `#![proptest_config(crate::testing::proptest_config::config())]`, the
  shared configuration that does this.
