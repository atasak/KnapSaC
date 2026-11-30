# Phase 7: help

This phase completes the help and makes `man.txt` reliable
([problem 9](../problems.md#9-generate_mansh-can-produce-incorrect-help)). It has
no design steps or design check. The help for each command is updated in the
step that changes the command. If `man.txt` is needed before this phase, 7I1 can
move to an earlier phase. Once it is done, later command changes must also
regenerate `man.txt`.

- [ ] 7I1: **Reliable help file** (stands alone). Make `generate_man.sh`
  build the program first, run from the correct directory and stop on errors. It
  should include every command and leave out local settings. It should replace
  `man.txt` only after everything succeeds. *Done when:* the script works from
  any directory, a failed run leaves `man.txt` unchanged, and the file contains
  every command and no local paths.
- [ ] 7I2: **Complete help** (after 5I8, 7I1). Compare the help for all
  commands with the [design](../../design/command-line-interface.md), correct it
  and regenerate `man.txt`. *Done when:* the help matches the design and the
  program, and the new `man.txt` is committed.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
