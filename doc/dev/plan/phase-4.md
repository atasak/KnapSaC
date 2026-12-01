# Phase 4: modules and compilers

This phase builds the commands that a compiler needs for stray and standalone
modules. It does not need packages. [Phase 6](phase-6.md) comes next, and
connects `sac2c` to these commands.

The program from phase 3 has no commands yet. The commands may differ from the
thesis where that is clearly better. Describe each difference in the
[design](../../design/command-line-interface.md).

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

Points for the design steps:

- **Command behaviour** (3D10). What happens on repeated calls? How are output
  locations updated? What should error codes and output look like? Which commands
  of the thesis should change? Needed for 4I1 and 4I4. See the gaps in the
  [commands](../../design/command-line-interface.md#gaps-and-contradictions) and
  in [resolution](../../design/dependency-resolution.md#gaps-and-contradictions).
- **Search and choices** (3D7, 3D10). In what order are candidates listed? Who
  shows the prompt, and what does choice 0 store? How does the compiler pass on
  what the fallback found, and when are two candidates the same module? How does
  KnapSaC know that it cannot ask? Which commands change a recorded choice? Follow
  the rule that
  [KnapSaC never guesses](../../design/dependency-resolution.md#resolving-a-module-name).
  Add or revise implementation steps for all of this. Needed for 4I3 and 4I4. See
  the [gaps](../../design/dependency-resolution.md#gaps-and-contradictions).
- **One `resolve` operation** (3D7, 3D10). What exactly are its input, output and
  errors? Leave room for the project for which it is called, which phase 5 needs.
  How is a chosen module identified and checked again? How is the previous choice
  highlighted, and how is the warning shown if KnapSaC cannot ask? Revise 4I2 to
  4I4, including which separate commands are still needed. Follow the
  [procedure](../../design/dependency-resolution.md#resolving-a-module-name), and
  update the [commands](../../design/command-line-interface.md) and
  [change II](../../design/sac-compiler-integration.md#change-ii-find-dependencies).
- **SaC-specific behaviour** (3D10). The core and its interface should not depend
  on SaC. Is `mark-as-module` still needed, or can this be done in a way that
  suits any compiler? Needed for 4I1, and for change I in phase 6.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 4I1: **Items** (3D7, this phase's design; after 3I2, 3I3). Implement
  [`add`, `mark-as-module`, `remove`, `get` and `has`](../../design/command-line-interface.md#item-commands)
  for modules and executables. Renaming a module must update dependencies on it,
  or be refused. Test exit codes, errors (problem 8), relative paths (problem 4)
  and repeated calls. Avoid problems 10 to 12 of the
  [refactor branch](../problems.md#missing-or-incorrect-behaviour).
- [ ] 4I2: **Dependencies** (after 4I1). Implement
  [`dependencies … add`, `get` and `has`](../../design/command-line-interface.md#dependency-commands)
  for stray and standalone modules. Refuse dependencies on executables.
- [ ] 4I3: **Search and choices** (this phase's design; after 4I1). Implement
  [`search`](../../design/command-line-interface.md#search), with a fixed order
  and the fallback choice. Test no, one and several candidates. A missing file or
  invalid entry must not stop other searches (problem 3).
- [ ] 4I4: **Resolving a module name** (3D7, this phase's design; after 4I2,
  4I3). Implement the `resolve` operation with the complete
  [procedure](../../design/dependency-resolution.md#resolving-a-module-name), and
  its command. Test it by running the program as a compiler would. Use a simple
  test compiler instead of `sac2c`. Check:
    - output, exit codes, and what happens when KnapSaC cannot ask, with and
      without a previous choice;
    - remembered choices, new candidates, keeping or changing a choice, and
      candidates that disappear;
    - simultaneous use, and changes to the registry while the developer chooses.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
