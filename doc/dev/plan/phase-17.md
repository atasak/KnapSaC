# Phase 17: help

This phase completes the program's built-in help. The help for each command is
updated in the step that changes the command.

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

**A `knapsac help` command:** `knapsac help` is an alias of `knapsac -h`, which
the [command-line page](../../design/command-line-interface.md) does not have.
Phase 15 turns off clap's own `help` subcommand, because its help lacks the
targets and the table of `sac2c`'s options (R10 of phase 15's full review).
Decide whether `knapsac help <command>` gives the help of `knapsac <command>
-h`, and what `knapsac help` with an unknown command does. Then add the command
to the design and to 17I1, or as a step of its own.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 17I1: **Complete help** (10D8; after 15I8, 15I9, 13I5, 16I2). Compare the
  built-in help of `knapsac` and of every command on the
  [command-line page](../../design/command-line-interface.md#commands) with the
  design, including the global options, and correct it.
  *Done when:* every command and option of the design is in the help, the help
  has nothing that the design does not have, and `-h` of each command exits
  with 0.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
