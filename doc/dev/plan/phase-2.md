# Phase 2: safe code

This phase comes directly after the workflow. It makes the tests and the current
commands safe. It does not depend on
[the decision about the refactor branch](../roadmap.md), and has no design steps
or design check.

- [ ] 2I1: **Safe tests** (stands alone). Fix
  [problem 2](../problems.md#2-the-tests-affect-files-outside-the-project) in the
  unit tests **and** the documentation tests:
    - Give each test its own new temporary directory. If this needs a new
      dependency, ask the user first.
    - Replace clones from GitHub with temporary local repositories.
    - Make the `should_panic` tests check for the intended error.
    - Make `test_save` work on its own.

  **Do not run any tests until all of them have been rewritten.** First, read
  every unit test and documentation test. Search for `temp_dir`, fixed file
  names, URLs, and code that deletes files. Show the user the results, and ask
  before the first run. Then run the unit tests, followed by the documentation
  tests and the full test suite.

  When the tests are safe, remove the ban on running them from the root
  `CLAUDE.md`, the work instructions, the procedures and `all_checks.py`.
  Keep the rules about running the program and testing Git operations.

  *Done when:* no test uses a shared path or the network, each unit test also
  passes on its own, `cargo test --workspace` passes twice in a row, the results
  are in [What is implemented](../implemented.md), and the ban is removed.
- [ ] 2I2: **Safe `manifest.json`** (after 2I1). Stop `add` and `download` from
  overwriting the file
  ([problem 1](../problems.md#1-add-and-download-overwrite-manifestjson)). Never
  replace a file that is not a valid KnapSaC manifest, and keep the contents of
  one that is. Check everything before writing. If `add` and `download` will not
  be kept, the user may choose to disable them instead. *Done when:* tests cover
  a new file, a KnapSaC manifest, another tool's file, a downloaded manifest and
  a failed save. If the commands are disabled, tests show that they change
  nothing.
- [ ] 2I3: **Automatic checks** (after 2I1). Run builds and tests automatically
  on every supported platform. Ask the user which service and platforms to use.
  *Done when:* the user has pushed the setup, and the checks pass on each chosen
  platform.
- [ ] 2I4: **Other problems in the current commands** (after 2I1, 2I2). Ask the
  user whether the current commands will be used before they are replaced. If so,
  split this step and fix
  [problems 3 to 8](../problems.md#confirmed-defects), with a test for each. If
  not, record that decision in phase 3, so that the new code avoids these
  problems. *Done when:* the fixes are tested, or the decision is recorded.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
