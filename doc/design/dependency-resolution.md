# Dependency resolution

In KnapSaC, resolving a dependency means finding out which module a name in the
source code refers to, and where its build artifacts are. Once a choice has been
made, KnapSaC stores it for later builds (thesis §6.2.3).

KnapSaC does **not** use version ranges or a constraint solver. The thesis
mentions solvers only as a possible improvement (§11.1.2). Unlike in the thesis,
KnapSaC uses a [lock file](packages-and-versioning.md#manifest) for the
dependencies of projects and packages.

## Which dependencies are allowed

| From | To stray | To standalone | To package module | To executable |
|---|---|---|---|---|
| Standalone module | Yes | Yes | Yes | No |
| Executable | Yes | Yes | Yes | No |
| Package module | No | No | Yes | No |

Stray modules are not managed, so KnapSaC does not record their dependencies.
The table combines §7.1 with Figures 49–51. For executables, §7.1.2 only says
that they can depend on other modules. B.13 shows an executable with a stray
dependency.

## Resolving a module name

A compiler has a module name and the source path of the file it is compiling.
That file must already be registered. This is the general form of the procedure:

```text
resolve(current_source, name, fallback_result):
    previous = the recorded dependency called name, if any
    candidates = modules called name in the registry,
                 and fallback_result, if any
    if two candidates are the same module:
        count them as one
    if there is a previous choice, and no new candidate since then:
        return its output location, or fail if it no longer works
    if there is a previous choice:
        if the developer can be asked:
            ask the developer to choose, and highlight the previous choice
        else:
            show a warning, and return the previous choice's output location,
            or fail if it no longer works
    else if there are no candidates:
        fail
    else if there is one candidate:
        choose it
    else if the developer can be asked:
        ask the developer to choose
    else:
        fail
    record the chosen module as a dependency, with all current candidates
    return its output location
```

**KnapSaC never guesses.** Without a previous choice, it only chooses
automatically if there is one possible module, including what the fallback finds.
Otherwise, it asks. If it cannot ask, for example in an automated build, it fails
with a clear message. A developer must be able to change a recorded choice.

**A new candidate makes KnapSaC ask again.** It highlights the previous choice,
so that it is easy to keep. This differs from §7.4.1, where a newly registered
module with the same name has no effect once there is a choice.

- **A candidate is new** if it has the right name and was not a candidate at the
  last choice. This includes standalone modules, modules found by the fallback,
  and other versions of a package. KnapSaC stores all candidates with each
  choice, also if there was only one and it was chosen automatically. Keeping the
  previous choice stores the new candidates too, so KnapSaC does not ask about
  them again.
- **Other changes do not make KnapSaC ask.** Examples are a rebuild, a new output
  location of a registered module, and the removal of a candidate that was not
  chosen.
- **If KnapSaC cannot ask, it uses the previous choice and shows a warning.** It
  asks in the next build in which it can, because it does not store the new
  candidates until then. Installing something unrelated therefore does not break
  an automated build. If the previous choice no longer works, the build fails.

The compiler must therefore check its fallback in every build. There can also be
a question for each file that uses a package when a new version is installed.

**`resolve` never uses the network.** It only considers modules that are
installed or found by the fallback. A version that is not installed only becomes
a candidate when it is installed. Checking for new versions is a
[separate operation](limitations-and-future-work.md#long-term-direction), planned
for later.

**This is one operation in the library**, which is also available as a command.
The caller passes the current file, the name and what its fallback found. It
receives the output location, the candidates to choose from, or an error. A
choice identifies the module itself, not its number in a list. KnapSaC checks the
choice again and records it under one lock, but holds no lock while waiting for
the developer. In the thesis, the compiler makes several separate calls, so the
registry can change between them, and each compiler needs its own copy of the
rules. The separate commands can still be used to look things up and to make
changes by hand.

This differs from the procedure for SaC in the thesis (§10.1.2, p. 52). That one
uses the fallback only if the registry has no module with that name, or if the
developer chooses it. If the registry has exactly one, it is chosen without
checking the fallback. A module registered for one project could then be chosen
in another project, instead of the module that its compiler would have found.

The compiler then checks whether the library exists at that location. When
loading a module, it also keeps the location for the linker (§10.1.3). See
[SaC compiler integration](sac-compiler-integration.md).

A module found only by the fallback is recorded as a stray dependency (§10.1.2).
That entry needs an output location, so the fallback must find the module first.

### Dependencies of packages

A project's [lock file](packages-and-versioning.md#manifest) records the exact
versions and source code of **all** its package dependencies, including their own
dependencies. For example, project `P` uses `X 1.0.0`, and `X`'s lock file says
`Y 2.1.0`:

- **By default, `X` uses the version in its own lock file.** A new version of `Y`
  does not lead to a question about `X`.
- **The developer can choose another version for `P`**, such as `Y 2.2.0`. This
  is stored in `P`'s lock file. It does not affect other projects, and downloaded
  source code never changes. `X`'s maintainer may not have tested `X` with that
  version.
- **KnapSaC never solves a conflict itself.** If the language cannot use the
  required versions together, KnapSaC asks the developer, or fails if it cannot
  ask. Suppose `P` uses `Y 2.2.0` directly, and `X` uses `Y 2.1.0`. SaC
  [cannot use both](#several-versions-in-one-build) in one program.
- **Each combination of versions needs its own build**, with its own output
  location. `resolve` must also know for which project it is called.
- **A file without a project** keeps its choices in the local registry. They only
  apply on that machine, and the file uses each package's defaults.

A maintainer can change the dependencies of the next version of their own
package. The change is stored in the package's lock file, and becomes part of that
version. Only package modules can be chosen.

## Finding the output location

| Kind | How to find the output location | Thesis |
|---|---|---|
| Stray | Use the location in the dependency entry. | Fig. 49 |
| Standalone | Look up the source path under `items`, then use its `output_path`. | §7.4.2, B.16 |
| Package | Find the package with the right identifier and version, then the module. Join the package root and the module's `output_path`. | §7.1.3, §8.1 |

The steps for package modules are **inferred** from the stored fields and
Figure 48. The thesis says only that the three stored values should be enough to
find the module. It also says that depending on package modules was not tested
(§13.3.3).

## Searching and choosing

This section describes `search` **in the thesis**. It does not match the
[procedure above](#resolving-a-module-name) yet, because it does not consider
what the fallback finds. See the [gaps](#gaps-and-contradictions).

`search` finds registered modules by identifier, which need not be unique. It
returns the source path or the output location (§7.2.1, B.8).

- **One candidate:** its path is returned directly (§10.1.2).
- **Several candidates:** a numbered list is printed. Number 0 stands for the
  fallback mechanism. To choose, the caller runs the command again and adds the
  number (B.8).

```text
[0]: Try to use fallback mechanism
[1]: /path/to/source/file/a.src
[2]: /path/to/source/file/other_a.src
[3]: jcuppen/foo::module_a @ 1.0.0
Which module_a do you want to use? [0..3]
>
```

Standalone modules are shown by source path. Package modules are shown as
`package::module @ version`. Executables have no identifier, so they never
appear.

Only modules in the local registry are searched. To use a package that is not
installed, a developer has to stop the build, download the package, and build
again. Searching online packages is future work (§13.2).

## Reproducibility

A dependency manager is reproducible if it can use recorded information to
recreate the same situation on any system (§7.4). The kinds of module offer
different guarantees:

| Kind | Guarantee | Limits |
|---|---|---|
| Stray | The recorded location is used. If the module has moved or been removed, resolution fails and does not silently pick another module (§7.4.1). | Changed artifacts in the same place are used. So is a different module moved to that place (footnote 29). |
| Standalone | The module can still be found when its output location changes, because dependencies store its source path (§7.4.2). | Works on one machine only, as paths can differ per machine or user (§7.4.2). Contents are not versioned. |
| Package | The same commit of a project, with its lock file, uses the same source code for all its package dependencies on every machine. KnapSaC detects if the source code of a version has changed since it was recorded. | Binaries and behaviour can differ, because they also depend on the compiler, its options and the system. Depends on the missing details below. |

Only package modules are meant to be reproducible on other machines. A program
can be reproduced there only if **all** its dependencies are package modules
(§7.4.3). The guarantee for packages differs from §7.1.3, which says that a
package module always behaves the same on every system. The design cannot
guarantee that, because it does not control the compiler or the system. Version
tags alone are not enough to guarantee the same source code either, because they
can be moved.

## Safety

Safety means that installing something unrelated never changes existing programs
or packages (§7.5). An update should also never be used without the developer's
consent (§6.5.3).

- **Stray and standalone modules** have no versions. If one changes, the modules
  and executables that use it get the change when they are recompiled. Depending
  on the linking method, they may get it even without recompiling (§7.5.1,
  footnote 30).
- **Package modules** can depend only on package modules, so changes to stray or
  standalone modules do not affect them (§7.5.2).

> **Limitation:** the linker can undo a correct choice. If it searches
> directories by library name, it may pick a library with the same name from
> another directory, even when KnapSaC returned the right location (§9.4.1,
> §10.3.2). These guarantees therefore also need
> [linking by absolute path](sac-compiler-integration.md#change-v-link-by-absolute-path),
> which the thesis designs but did not implement (§10.4, §13.1).

## Several versions in one build

Several versions of a package can be *installed* together. That does not mean
that one program can *use* them together. SaC treats modules with the same name
as one module, whatever their version (§9.2, §9.4.2). It is possible to wrap one
module in another module with a different name and re-export its symbols
(§9.4.1). KnapSaC does not automate this, and it does not resolve version
conflicts.

## Gaps and contradictions

- **Which command checks a dependency.** For this check, §10.1.2 refers to
  `has by-id` and `has by-source` (B.6, B.7). Those search the whole registry.
  Only `dependencies has` (B.17) checks the dependencies of one item, so the
  first step needs that command. `has by-id` fits the second check.
- **Recording a package module.** In §10.1.2, the compiler adds a dependency
  using the *source path* from the search. The command for package modules
  instead needs the package identifier, version and module identifier (B.15).
  The thesis does not say how to get these from the path. It also says this
  command is not implemented.
- **The rule for package modules.** The procedure adds unknown modules as stray
  dependencies. The thesis does not say what should happen if the file being
  compiled is a package module, which may not have stray dependencies. This also
  affects package modules that need a module known only to `sac2crc`. How they
  would use it while following the rule is not explained.
- **Choosing 0.** This tells the compiler to use the fallback. The command's
  output and exit code are not given. The thesis also does not say whether the
  result is stored as a stray dependency. If it is not, the choice cannot be
  reused.
- **The fallback as a candidate.** It is not decided how the compiler tells
  KnapSaC what its fallback found, how KnapSaC recognizes that two candidates
  are the same module, or how `search` shows one or no candidates. B.8 says that
  a search without a choice prints all options.
- **Stored candidates.** There is no format yet for the candidates that are
  stored with a choice. It is also not decided when two modules that only the
  fallback finds are the same module.
- **Dependencies of packages.** It is not decided how conflicts between versions
  are detected, how the developer chooses another version, or how KnapSaC finds
  the project that a file belongs to. The registry format has only one output
  location for each package module, so it cannot store several builds.
- **Order of candidates.** The order in which they are shown is not defined.
- **How to prompt.** §10.1.2 says that the developer is prompted, and the output
  ends in `>`. Yet B.8 passes the choice in a second call. The thesis does not
  say which program reads the answer, or how the caller tells a list from a path.
  It is also not decided how KnapSaC knows whether it can ask the developer.
- **Changing a choice.** This must be possible, but it is not decided how.
  Removing dependencies is part of the concept, but there is
  [no command for it](command-line-interface.md#operations-without-a-command).
- **Failed lookups.** The thesis does not specify what happens if the stored
  target is missing, or if there are dependency cycles.
- **Output location changes.** §7.4.2 relies on the registry having the new
  output location. The SaC procedure adds a file only if it is not registered,
  and the thesis does not say how an existing entry is updated, or whether `add`
  overwrites it.
- **Detecting changed source code.** KnapSaC must detect if the source code of a
  package version has changed, but it is not decided how. Nothing in the registry
  format identifies the exact source code, and `upload` allows forced pushes. One
  option is to store the Git commit.
