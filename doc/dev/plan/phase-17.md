# Phase 17: help

This phase completes the program's built-in help, and adds a user guide. The
help for each command, and the guide, are updated in the step that changes
what they describe.

- [x] **Design steps** (*Steps and phases* in doc/dev/claude.md).

- [ ] 17D1: **The user guide** (stands alone). Design documentation for SaC
  developers that tells them how to make and use packages, by example, and
  links to the design for the details. Decide:
  - where it lives, such as a *User guide* part of the book in `doc/guide/`,
    and how it reaches users who do not read the book;
  - its pages and their order. Candidates: making a package with
    `knapsac init`, its `KnapSaC.toml` and where its SaC sources go, the
    library and the executables, building and running, dependencies from each
    source (the package index, Git with `version`, `branch` or `rev`, and a
    path), the lock file and `knapsac update`, profiles and options of
    `sac2c`, C files and build scripts, the central cache, and adding a
    package to the index;
  - how its examples are kept correct: run by hand once, or checked by a test;
  - how later steps keep it up to date, in the work instructions or the
    procedures.
  Then give 17I2 its *Done when*.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 17I1: **Complete help** (10D8; after 15I8, 15I9, 13I5, 16I2). Compare the
  built-in help of `knapsac` and of every command on the
  [command-line page](../../design/command-line-interface.md#commands) with the
  design, including the global options, and correct it. Add
  [`knapsac help`](../../design/command-line-interface.md#knapsac-help).
  *Done when:* every command and option of the design is in the help, the help
  has nothing that the design does not have, and `-h` of each command exits
  with 0; tests show that `knapsac help`, `knapsac help build`,
  `knapsac help cache clean` and `knapsac help build opt` print the same as the
  matching `-h` to standard output and exit with 0, and that
  `knapsac help <unknown>` and `knapsac help clean all` exit with 2.

- [ ] 17I2: **User guide** (17D1; after 17I1, 16I2, 20I5). Write the user
  guide as 17D1 describes it, and link to it from `doc/introduction.md`.
  *Done when:* this step gets its *Done when* from 17D1.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
