# Phase 17: help

This phase completes the program's built-in help, and adds a user guide. The
help for each command, and the guide, are updated in the step that changes
what they describe.

- [x] **Design steps** (*Steps and phases* in doc/dev/claude.md).

- [x] 17D1: **The user guide** (stands alone). Design documentation for SaC
  developers that tells them how to make and use packages: where it lives, its
  readers, its pages, how its examples are kept correct and how later steps
  keep it up to date.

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

- [ ] 17I2: **User guide** (17D1; after 17I1, 16I2, 20I5). Write the
  [user guide](../docs.md#the-user-guide) in `doc/guide/`, with the pages in
  the order of *Its pages*, as a *User guide* part of `doc/SUMMARY.md` after
  the introduction. Write `README.md` in the repository's root. Link to the
  guide from `doc/introduction.md`, and name `doc/guide/` there.
  *Done when:* the guide has the pages of *Its pages* with their contents;
  every command on the
  [command-line page](../../design/command-line-interface.md#commands) and each
  source of a dependency has an example; every example was run as *Its
  examples* says and shows the program's output; and `README.md` has the
  description, the installation, the quick start and the link.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
