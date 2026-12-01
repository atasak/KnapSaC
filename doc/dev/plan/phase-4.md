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

- [ ] 4I5: **Switch to the new registry** (3D3, this phase's design; after 2I4,
  3I1, 3I2, 3I3; R16). In one step, remove all current commands and the old data
  model, and make the program use the new registry. Old and new commands must
  never use the same file, because the formats are incompatible, and `add`,
  `remove` and `search` work differently in the design. Follow 3D3's
  decisions about existing data, the current commands and `initialize`. Never
  overwrite an old registry without the user's permission. Remove dependencies
  that are no longer used. *Done when:* no old command or data model is left, the
  build and tests pass, and a test shows that an old registry is handled as
  designed.
- [ ] 4I6: **Update `clap`** (after 4I5; R7). Update it from 3.2.25 to 4.6.10, or
  a newer version if there is one, before adding new commands. Read the release
  notes first. Version 4.0 removed `parse(from_os_str)` and changed the help
  layout. Version 4.6 needs Rust 1.85. *Done when:* the build and tests pass, and
  the user has seen the differences between the help before and after.
- [ ] 4I1: **Items** (3D7, this phase's design; after 3I2, 3I3, 4I5, 4I6).
  Implement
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
