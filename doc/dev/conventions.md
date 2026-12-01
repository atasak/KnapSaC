# Code conventions

These rules apply to **new and changed code**. Existing code does not follow all
of them yet. It is changed when a planned step touches it, not separately.
Reviews check new and changed code against this page.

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

## Files and data

- **Check everything before changing anything.** An operation that fails does
  not report success or leave the registry half-changed.
- **Never overwrite a file that KnapSaC does not recognize as its own.**
- **Code receives the registry path from its caller.** Library code never
  chooses a path in the home directory itself.

## Types

- **Use a separate type for each kind of identifier**, such as package and
  module identifiers, instead of a plain `String`. This prevents them from being
  mixed up.

## Tests

- **Tests of `foo.rs` are in `foo_test.rs`** next to it. The parent module
  declares them with `#[cfg(test)] mod foo_test;`. They use the module's
  non-private interface. Do not split a test file by topic.
- **Each test uses its own new temporary directory**, also in documentation
  tests. If it uses the program or Git, this directory is outside every
  repository. Tests never use fixed names in a shared directory. They do not
  depend on other tests or on their order.
- **Tests do not use the network, the user's registry or the user's Git
  settings.** They set the registry path explicitly. Git tests use temporary
  local repositories, also as remotes. Before each operation that uses a
  repository, they check that Git finds the intended repository root, or none if
  there should be no repository.
    - **Exception:** `libgit2` may read the user's and system's Git settings,
      because `git2` can only prevent this with `unsafe` code. They must not
      affect what a test checks, or make a clone use another location. The test
      support crate in `src/test_support` checks the remote's settings before a
      clone. Tests use it to create their directories and repositories.
    - **Accepted risk:** this check can miss conditional settings (`includeIf`)
      that only apply to the clone, because libgit2 compares them with each
      repository's own Git directory and `HEAD`. They could still make the clone
      use another location, including the network, or write outside the test's
      directory. This needs unusual settings. Checking another repository would
      only reduce the risk, and preventing it needs `unsafe` code.
- **A test for an error checks for that specific error.** A failure during setup
  must not make the test pass.
- **Use property tests where a rule holds for many inputs.** Examples are saving
  and reloading a registry without changes, never panicking on an invalid file,
  and keeping the
  [registry rules](../design/registry-format.md#rules-for-a-consistent-registry)
  after any series of operations. Keep unit tests for important examples. Add a
  unit test for each failure that a property test finds. The library for
  property tests is a new dependency, so it must be planned in a step first.
