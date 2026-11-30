# Remaining work

This page first lists the decisions that are needed. It then gives the tasks in
order of priority. [What is implemented](implemented.md) and
[Known problems](problems.md) contain the evidence.

## Decisions

| | Question | Needed before |
|---|---|---|
| D1 | Is there any newer code, for KnapSaC or `sac2c`, that should be used? The thesis describes [features that are not here](README.md#the-thesis-compared-with-the-code). | Choosing D2 |
| D2 | How should `module_deps_refactor_2` be used? See the [options](#options-for-module_deps_refactor_2). | Phase 1 |
| D3 | Must existing registries and manifests be converted? Must the current commands keep working? | Task 1.1 |
| D4 | What should happen in the cases that the design leaves open? See [below](#design-decisions). | The tasks listed there |
### Options for `module_deps_refactor_2`

| Option | Advantages | Disadvantages |
|---|---|---|
| **A. Keep the current code** and change it step by step | Keeps a program that compiles, the configurable registry path and the existing tests as a starting point | Almost the entire data model must change, and similar work on the branch would be repeated |
| **B. Merge the branch** and fix it | Quickly adds a model and operations close to the design, and keeps the branch's history | The current program stops compiling. It also brings in the [branch's problems](problems.md#problems-in-module_deps_refactor_2), including the Git and data risks, and it has no tests. The branch's files have different paths, so the merge needs extra care. |
| **C. Port the useful parts** to the current layout, in small, tested steps | Uses the branch's model, fixes problems along the way, and allows the program to be updated at each step | Takes more work at first than a merge. The branch's history is not merged automatically. |
| **D. Start again from the design** | Nothing is inherited from the old code | Repeats useful work, and the design's open questions still need answers |

### Recommendation

**Option C: port the useful parts of `module_deps_refactor_2` in small, tested
steps.** Settle D1 first. If newer code turns up, compare it with the design and
the branch before starting to port.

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

### Design decisions

These questions come from the gaps on the design pages:

| Decide before | Questions | Details |
|---|---|---|
| Task 1.1 | How should package module dependencies be stored? How are locks, format versions and paths handled? | [Registry format](../design/registry-format.md#gaps-and-contradictions) |
| Tasks 2.1 and 2.4 | What happens on repeated calls? How are output locations updated? What should error codes and output look like? | [Commands](../design/command-line-interface.md#gaps-and-contradictions) and [resolution](../design/dependency-resolution.md#gaps-and-contradictions) |
| Tasks 2.3 and 2.4 | In what order are candidates listed? Who shows the prompt, and what does choice 0 store? | [Resolution](../design/dependency-resolution.md#gaps-and-contradictions) |
| Phase 3 | What is a package's identifier? How are versions chosen, tagged and referenced? What is in the manifest? When do identifiers change? What happens after an error? | [Packages and versioning](../design/packages-and-versioning.md#gaps-and-contradictions) |
| Phase 4 | How are package modules compiled? How exactly are libraries linked? | [SaC compiler integration](../design/sac-compiler-integration.md#gaps-and-contradictions) |

## Work needed to match the design

The phases are in order of priority. "After" gives the tasks or decisions that
must come first.

### Phase 0: make the current code safe

These tasks do not depend on the decision about the branch.

| Task | Work | After |
|---|---|---|
| 0.1 | **Make the tests safe.** Give each test its own temporary directory. Replace clones from GitHub with local test repositories. Make `should_panic` tests check for the intended error, and make `test_save` work on its own. Then run the full test suite, including the documentation tests, and record the results. | – |
| 0.2 | **Stop `add` and `download` from overwriting `manifest.json`.** Never replace a file that is not a valid KnapSaC manifest. Check everything before writing. Test a new file, a KnapSaC manifest, another tool's file, a downloaded manifest, and a failed save. If `add` and `download` will not be kept, they can be disabled instead. | 0.1 |
| 0.3 | Decide whether to commit `Cargo.lock` (recommended, because the project contains a program). Run builds and tests automatically on every supported platform. | 0.1 for tests |
| 0.4 | If the current commands will be used before they are replaced, fix [problems 3 to 8](problems.md#confirmed-defects) and test each fix. Otherwise, make sure the new code does not have the same problems. | 0.1, and the answer to D3 |

### Phase 1: build the foundation

| Task | Work | After |
|---|---|---|
| 1.1 | **Port the data model.** Start with the registry, modules and dependencies from `module_deps_refactor_2`. Use the [designed JSON format](../design/registry-format.md), including versions in package dependencies. Follow the decision about old data in D3. Add tests for loading and saving each example in the design. | 0.1, D1–D3, and the D4 registry decisions |
| 1.2 | **Make storage reliable.** Keep the registry path configurable and return errors instead of crashing. Protect files from partial writes and simultaneous changes. Handle paths consistently. Test failures and simultaneous changes. | 1.1 |
| 1.3 | **Enforce the [registry rules](../design/registry-format.md#rules-for-a-consistent-registry).** Include removing and renaming modules, and identifiers shared by modules with different source paths. Test each rule. | 1.1 |

If option A, B or D is chosen, the same tasks still apply, but the starting code
differs. With option B, do not release or use the Git operations before
completing the matching tasks in phase 3.

### Phase 2: support modules and compilers

This is the smallest useful version for a compiler. It does not need packages.

| Task | Work | After |
|---|---|---|
| 2.1 | **Register items.** Implement [`add`, `mark-as-module`, `remove`, `get` and `has`](../design/command-line-interface.md#item-commands) for modules and executables. Renaming a module must update dependencies on it, or be refused. Test exit codes and repeated calls. | 1.2, 1.3, and the matching D4 decisions |
| 2.2 | **Handle dependencies.** Implement [`dependencies … add`, `get` and `has`](../design/command-line-interface.md#dependency-commands) for stray and standalone modules. Refuse dependencies on executables. | 2.1 |
| 2.3 | **Add search and choices.** Implement [`search`](../design/command-line-interface.md#search), with a fixed order and the fallback choice. Test no, one and several candidates. | 2.1, and the matching D4 decisions |
| 2.4 | **Test the complete [resolution procedure](../design/dependency-resolution.md#resolving-a-module-name)** by running the program as a compiler would. Use a simple test compiler instead of `sac2c`. Check output, exit codes, remembered choices and simultaneous use. | 2.2, 2.3, and the matching D4 decisions |

### Phase 3: support packages

Test Git operations only with temporary local repositories, including local
remotes. Check the result of every `git` and compiler command. Commit only the
intended files, and never change existing commits or push to an unexpected
remote.

| Task | Work | After |
|---|---|---|
| 3.1 | **Create packages.** Implement [`package create`](../design/packages-and-versioning.md#create). Check everything before changing files or the registry. Handle executables, duplicate identifiers and existing output directories. Update only dependencies on the exact modules being moved. | 1.2, 1.3, 2.1, 2.2, and the D4 package decisions |
| 3.2 | **Write and import the [manifest](../design/packages-and-versioning.md#manifest).** Include dependencies, and do not overwrite files that belong to other tools. | 0.2, 1.1, 1.2, and the D4 package decisions |
| 3.3 | **Build modules** using the [`language` fields](../design/packages-and-versioning.md#building-modules), and report failed builds. | 3.1 |
| 3.4 | **Support [dependencies on package modules](../design/dependency-resolution.md#finding-the-output-location).** Add `add package-module` with a version. Extend `get`, `has by-source`, `search` and the `dependencies` commands to package modules where the design requires it. Test several installed versions, and the rule that package modules depend only on package modules. | 2.2–2.4, 3.1 |
| 3.5 | **Publish versions.** Implement [`package publish`](../design/packages-and-versioning.md#publish). If any step fails, do not report success or save a version that was not published. Test existing staged changes, existing tags, and failed commits and tags. | 3.1, 3.2 |
| 3.6 | **Upload packages.** Implement [`package upload`](../design/packages-and-versioning.md#upload). Check the remote, the tag and the final manifest before pushing. Test existing remotes and failed pushes. | 3.5 |
| 3.7 | **Download packages.** Implement [`package download`](../design/packages-and-versioning.md#download) for a specific version. Import the manifest, build the modules, and register the package only after everything succeeds. Clean up after errors. | 3.2–3.5 |
| 3.8 | **Test the whole process:** create, publish, upload and download a package using a local remote, then use one of its modules as a dependency. | 3.4–3.7 |

The concept also allows packages and package modules to be removed, although it
has [no command for this](../design/command-line-interface.md#operations-without-a-command).
Support for removing them in `remove` is listed under
[optional future work](#optional-future-work).

### Phase 4: connect SaC

`sac2c` is not in this repository. Find the version to use and check it **before**
changing anything.

| Task | Work | After |
|---|---|---|
| 4.1 | **Check `sac2c`** for [changes I to IV](../design/sac-compiler-integration.md#overview), and compare its calls with KnapSaC's commands. | D1 |
| 4.2 | **Complete changes I to IV** where needed. Test with and without KnapSaC, and check that the `sac2crc` fallback works. Start with stray and standalone modules. | 2.4, 4.1, and the D4 compiler decisions |
| 4.3 | **Test SaC with package modules.** | 3.8, 4.2 |
| 4.4 | **Implement [change V](../design/sac-compiler-integration.md#change-v-link-by-absolute-path).** Test libraries with the same name on Linux and macOS, when linking and when running programs. | 4.2, and the D4 linking decisions |

Change V is listed here because it is part of the thesis design, and the linker
can use the wrong library without it. The thesis *also* calls it future work
(§13.1), because it was not implemented. **Basic use in phases 2 and 3 does not
depend on it, but the [safety guarantees](../design/dependency-resolution.md#safety)
do.**

### Phase 5: documentation

| Task | Work | After |
|---|---|---|
| 5.1 | Update the help when commands change. Make `generate_man.sh` build the program first, run from the correct directory and stop on errors. It should include every command, leave out local settings, and replace `man.txt` only after everything succeeds. | Any command change; finish after phase 3 |
| 5.2 | Update these pages after each phase with the new state and test results. Update the design when a D4 question is settled. | Each phase |

## Optional future work

These are ideas from the thesis. Except where noted, they are **not** needed to
complete the phases above. The
[full list](../design/limitations-and-future-work.md#future-work) gives more
detail:

- Offer packages from online sources in search results, and install the chosen
  package (§13.2).
- Support packages and package modules in `remove` (§13.3.2). First decide what
  should happen to modules that depend on them.
- Try KnapSaC with other compilers, or as a system package manager (§13.4).
- Study other package managers (§13.5) and work on a common standard (§13.6).
- Check versioning rules automatically (§11.0.1, ch. 12), or use constraint
  solvers (§11.1.2).
- Tell developers about new versions (§6.5.3). The thesis suggests this but does
  not design it or list it as future work.

The thesis also lists three improvements that are **already in the phases
above**: linking by absolute path (§13.1, task 4.4), correct renaming (§13.3.1,
task 2.1), and completing and testing package dependencies (§13.3.3, tasks 3.4
and 3.8).
