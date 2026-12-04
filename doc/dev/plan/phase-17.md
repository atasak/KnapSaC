# Phase 17: help

This phase completes the program's built-in help, and adds a user guide. The
help for each command, and the guide, are updated in the step that changes
what they describe.

- [x] **Design steps** (*Steps and phases* in doc/dev/claude.md).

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

- [ ] 17I2: **User guide** (after 17I1, 16I2, 20I5). Write a user guide in a
  new *User guide* part of the book, with its pages in `doc/guide/` and listed
  in `doc/SUMMARY.md`, before *Design*. It tells a SaC developer how to make
  and use packages, by example, and links to the design for the details:
  making a package with `knapsac init`, its `KnapSaC.toml`, where its SaC
  sources go, the library and the executables, building and running it, and
  depending on packages from each source: the package index, a Git repository
  (with `version`, `branch` or `rev`) and a path. It also covers the lock file
  and `knapsac update`, profiles and options of `sac2c`, C files and build
  scripts, the central cache, and how a package is added to the index. Add a
  link to it in `doc/introduction.md`.
  *Done when:* the guide covers each of these topics, every command on the
  [command-line page](../../design/command-line-interface.md#commands) and
  each source of a dependency has an example, and the examples were run with
  the program, as *Tests* in `doc/dev/claude.md` says, with the output that the
  guide shows.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
