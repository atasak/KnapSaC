# Implementation plan

This plan contains the work needed to match the [design](../../design/README.md),
in small steps. The evidence behind it is in
[What is implemented](../implemented.md) and [Known problems](../problems.md).
[The refactor branch](../roadmap.md) explains why the new code starts over.

KnapSaC is not in use, and is not released until it is ready. Phases 3, 4 and 6
build the first usable version, for stray and standalone modules with `sac2c`.
Packages come after that.

| Phase | Result |
|---|---|
| [1: workflow](../done/phase-1.md) | The project has a workflow for developing with AI |
| [2: safe tests](../done/phase-2.md) | The tests no longer damage files |
| [3: foundation](phase-3.md) | The old code is replaced. The registry follows the design, without packages, and is stored reliably |
| [4: modules and compilers](phase-4.md) | A compiler can use KnapSaC, without packages |
| [6: SaC](phase-6.md) | `sac2c` uses KnapSaC, without packages |
| [5: local packages](phase-5.md) | Packages can be created, built, published and used on one machine |
| [8: sharing packages](phase-8.md) | Packages can be uploaded, downloaded and used with `sac2c` |
| [9: backends as dynamic libraries](phase-9.md) | The program can load backends as dynamic libraries |
| [7: help](phase-7.md) | The help is complete |

**The order of the phases is their order in `doc/SUMMARY.md`.** A phase keeps its
number if it moves. When it is finished, its file moves to the
[finished phases](../done/index.md). Update the link in the table, but keep the
row.

**There is no coding in phases 1 and 2**, unless the phase itself needs it
([work instructions](../claude.md#steps-and-phases)). Phase 2 only changes the
tests. Changes and fixes to KnapSaC's code start in phase 3.

The steps in phases 3 to 6, 8 and 9 are a **starting point**. Each phase's design
steps revise them, and add a *Done when* where it is missing. The other phases
have no design steps.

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
