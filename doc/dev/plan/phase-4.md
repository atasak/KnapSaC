# Phase 4: modules and compilers

This phase builds the smallest version that is useful for a compiler. It does
not need packages.

- [ ] **Design steps** (*Steps and phases* in doc/dev/claude.md).

Points for the design steps:

- **Command behaviour.** What happens on repeated calls? How are output locations
  updated? What should error codes and output look like? Needed for 4I1 and 4I4.
  See the gaps in the
  [commands](../../design/command-line-interface.md#gaps-and-contradictions) and
  in [resolution](../../design/dependency-resolution.md#gaps-and-contradictions).
- **Search and choices.** In what order are candidates listed? Who shows the
  prompt, and what does choice 0 store? Needed for 4I3 and 4I4. See the
  [gaps](../../design/dependency-resolution.md#gaps-and-contradictions).

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 4I1: **Items** (this phase's design; after 3I2, 3I3). Implement
  [`add`, `mark-as-module`, `remove`, `get` and `has`](../../design/command-line-interface.md#item-commands)
  for modules and executables. Renaming a module must update dependencies on it,
  or be refused. Test exit codes and repeated calls.
- [ ] 4I2: **Dependencies** (after 4I1). Implement
  [`dependencies … add`, `get` and `has`](../../design/command-line-interface.md#dependency-commands)
  for stray and standalone modules. Refuse dependencies on executables.
- [ ] 4I3: **Search and choices** (this phase's design; after 4I1). Implement
  [`search`](../../design/command-line-interface.md#search), with a fixed order
  and the fallback choice. Test no, one and several candidates.
- [ ] 4I4: **The complete resolution procedure** (this phase's design; after 4I2,
  4I3). Test the
  [procedure](../../design/dependency-resolution.md#resolving-a-module-name) by
  running the program as a compiler would. Use a simple test compiler instead of
  `sac2c`. Check output, exit codes, remembered choices and simultaneous use.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
