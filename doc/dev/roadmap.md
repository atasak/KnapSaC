# The refactor branch

This page explains why KnapSaC starts over, and does not use the code from
`module_deps_refactor_2`. There is no newer code for KnapSaC or `sac2c` that could
be used instead. All planned work is in the
[implementation plan](plan/index.md). [What is implemented](implemented.md) and
[Known problems](problems.md) contain the evidence.

## Options for module_deps_refactor_2

| Option | Advantages | Disadvantages |
|---|---|---|
| **A. Keep the current code** and change it step by step | Keeps a program that compiles, the configurable registry path and the existing tests as a starting point | Almost the entire data model must change, and similar work on the branch would be repeated |
| **B. Merge the branch** and fix it | Quickly adds a model and operations close to the design in the thesis, and keeps the branch's history | The current program stops compiling. It also brings in the [branch's problems](problems.md#problems-in-module_deps_refactor_2), including the Git and data risks, and it has no tests. The branch's files have different paths, so the merge needs extra care. |
| **C. Port the useful parts** to the current layout, in small, tested steps | Uses the branch's model, and fixes problems along the way | Most of the code must be checked and changed, so little of it would be left. The branch's history is not merged automatically. |
| **D. Start over** from the design | Nothing is inherited from the old code, and nothing has to stay compatible | KnapSaC can do almost nothing until phase 4, and its tests must be written again |

## Decision

**Option D: start over, in this repository.** KnapSaC is not in use, and is not
released until it is ready. Anything may be removed before the first release.

- **The current code has a different purpose.** It manages Git packages, and does
  not resolve modules. It also has [serious problems](problems.md#confirmed-defects).
- **Little of the branch can be reused.** The design has moved further from the
  thesis. The branch's useful ideas are small: an enum for the three kinds of
  dependency, and items stored by source path. Even these must change. For
  example, a choice also needs its candidates, and a missing identifier should
  not be what marks an executable. The main operations change the data and then
  save it to a fixed file in the home directory. Many errors cause a panic.
- **There is nothing to keep compatible.** Old commands, registries and manifests
  do not have to keep working or be converted.

**What stays:** this repository with its documentation and workflow, and the test
support crate in `src/test_support`. It was written recently, and does not use
the library. The old code stays in Git's history.

Step 3I6 in [phase 11](plan/phase-11.md) removes the old library and program with
their tests. Keep the branches for reference until the rewrite is finished, but
do not merge them or copy code from them directly. **The new code must avoid the
[known problems](problems.md) of the old code and the branch.**
