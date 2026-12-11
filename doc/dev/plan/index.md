# Implementation plan

This plan contains the work needed to match the [design](../../design/README.md),
in small steps.

KnapSaC is not in use, and is not released until it is ready. It becomes a
package manager for SaC only, which works like Cargo does for Rust. Phase 10
designs it, and replaces the previous plan, phases 3 to 9, which was based on the
thesis. Phases 11 to 15 build the first usable version, with dependencies from
Git and from a path. Phase 16 adds the package index, and build scripts
and C code, which compile a package's C code. Phase 22 turns the standard
library and the integration tests of SacBase into packages, to test the
configuration and KnapSaC on real projects. Phases 18 and 19 add
commands that come after the first version, and phase 21 guides the developer
to dependency versions that work.

| Phase | Result |
|---|---|
| [1: workflow](../done/phase-1.md) | The project has a workflow for developing with AI |
| [2: safe tests](../done/phase-2.md) | The tests no longer damage files |
| [10: the new design](../done/phase-10.md) | The design describes KnapSaC as a package manager for SaC |
| [11: a clean start](../done/phase-11.md) | The old code is removed, and the new crate and checks are set up |
| [12: configuration and lock files](../done/phase-12.md) | KnapSaC reads `KnapSaC.toml` and reads and writes `KnapSaC.lock` |
| [13: the central cache](../done/phase-13.md) | Versions of packages are downloaded into the central cache |
| [14: version resolution](../done/phase-14.md) | The versions of all dependencies are chosen and locked |
| [15: building and running](../done/phase-15.md) | Dependencies are built in the cache, and projects are built and run with `sac2c` |
| [16: the package index, build scripts and C code](../done/phase-16.md) | Dependencies can refer to packages in the index on the SaC website, and packages can compile their own C code, from C files or with a build script, before `sac2c` builds them |
| [22: the standard library and the integration tests as packages](phase-22.md) | The standard library and the integration tests of SacBase are KnapSaC packages, and the integration tests run with KnapSaC |
| [17: help](phase-17.md) | The help is complete |
| [18: editing dependencies](phase-18.md) | `knapsac add` and `knapsac remove` change the dependencies in `KnapSaC.toml` |
| [21: guiding dependency choices](phase-21.md) | KnapSaC asks the developer questions where it now fails on dependencies, and offers versions installed on the system |
| [19: more commands](phase-19.md) | `knapsac tree`, `fetch` and `search`, and `--offline` |

**The order of the phases is their order in `doc/SUMMARY.md`.** A phase keeps its
number if it moves. When it is finished, its file moves to the
[finished phases](../done/index.md). Update the link in the table, but keep the
row.

**There is no coding in phases 1, 2 and 10**, unless the phase itself needs it
([work instructions](../claude.md#steps-and-phases)). Phase 2 only changes the
tests. Changes and fixes to KnapSaC's code start in phase 11.

The steps in phases 11 to 16 are a **starting point**. Phase 10's design steps
revise them, and add a *Done when* where it is missing. Only phase 10 has design
steps.

The development pages are updated
[in every step that affects them](../procedures/finish-step.md#the-tick), so
this is not a separate step.

## Writing steps

- **Names:** `3D1` is a design step and `3I1` an implementation step, both in
  phase 3. Design and implementation steps are numbered separately in each phase,
  starting at 1. A new step, including part of a split step, takes the phase's
  next unused number of its kind, even if the numbers are then out of order.
  Numbers are never reused. A step keeps its name if it moves to another phase.
- **Format:** each step is a checkbox that starts at the beginning of the line:
  `- [ ] 3I1: **Title** (dependencies). Text`. Indent its other lines. Done steps
  are ticked, not removed. Parts of a split step are indented checkboxes with
  their own names.
- **Dependencies** come after the title. Name design steps directly, and put
  "after" before implementation steps: `(3D1; after 2I1)`. Use `(stands alone)`
  if there are none. If a dependency is found later, add it. In the starting
  points, "this phase's design" means design steps that do not exist yet.
  Replace it with their names during the *Design steps* item.
- **Result:** *Done when* says how to check that the step is done. A step in a
  later phase may not have one yet. It must be added before the step starts.
- **Unnumbered items** are written in this form, for example for the wrap-up:
  `- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).` *Design steps* refers
  to *Steps and phases* instead. Everything between *Design steps* and the next
  checkbox belongs to it, such as its points, which are not indented.

The session start hook reads this format and the plan's list in
`doc/SUMMARY.md`. Its tests check the format of both. It only reports a finished
phase if *Wrap-up* is ticked and no checkbox is open at any level.
