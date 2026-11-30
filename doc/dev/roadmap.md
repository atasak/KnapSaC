# The refactor branch

This page compares the ways to use `module_deps_refactor_2`. **No choice has been
made yet.** This is decided during the design of
[phase 3](plan/phase-3.md), after checking whether there is newer code. All
planned work is in the [implementation plan](plan/index.md).
[What is implemented](implemented.md) and [Known problems](problems.md) contain
the evidence.

## Options for module_deps_refactor_2

| Option | Advantages | Disadvantages |
|---|---|---|
| **A. Keep the current code** and change it step by step | Keeps a program that compiles, the configurable registry path and the existing tests as a starting point | Almost the entire data model must change, and similar work on the branch would be repeated |
| **B. Merge the branch** and fix it | Quickly adds a model and operations close to the design, and keeps the branch's history | The current program stops compiling. It also brings in the [branch's problems](problems.md#problems-in-module_deps_refactor_2), including the Git and data risks, and it has no tests. The branch's files have different paths, so the merge needs extra care. |
| **C. Port the useful parts** to the current layout, in small, tested steps | Uses the branch's model, fixes problems along the way, and allows the program to be updated at each step | Takes more work at first than a merge. The branch's history is not merged automatically. |
| **D. Start again from the design** | Nothing is inherited from the old code | Repeats useful work, and the design's open questions still need answers |

## Recommendation

**Option C: port the useful parts of `module_deps_refactor_2` in small, tested
steps.** First check whether there is newer code. If there is, compare it with
the design and the branch before starting to port.

- **The branch has the right structure.** It has maps for packages and items, a
  distinction between modules and executables, and the three kinds of dependency.
  Dependencies belong to the item or package module that needs them. Changing
  the current code step by step would mean building all of this again.
- **Merging is risky.** The program would stop compiling, and no tests would show
  whether fixes work. The branch's Git operations can push to the wrong remote or
  commit unrelated changes.
- **Porting can be done in a useful order.** The module, dependency and search
  code can be ported first. Most of it does not need the riskier package
  operations, which can follow once their behaviour is decided and tested.

Keep the branches for reference until the port is finished. **Do not port
`Registry::publish` or `Registry::upload` as they are.**
