# Dependency resolution

In KnapSaC, resolving a dependency means finding out which module a name in the
source code refers to, and where its build artifacts are. Once a choice has been
made, KnapSaC stores it for later builds (thesis §6.2.3).

KnapSaC does **not** use version ranges, a constraint solver or a lockfile. The
thesis mentions solvers only as a possible improvement (§11.1.2).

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
That file must already be registered. This is the general form of the procedure
the thesis gives for SaC (§10.1.2, p. 52):

```text
resolve(current_source, name):
    if current_source has no dependency called name:
        if the registry has no module called name:
            find name with the fallback mechanism
            record it as a stray dependency
        else:
            if there is one candidate:
                choose it
            else:
                ask the developer to choose, or to use the fallback
            record the chosen module as a dependency
    return the output location of the dependency called name
```

The compiler then checks whether the library exists at that location. When
loading a module, it also keeps the location for the linker (§10.1.3). See
[SaC compiler integration](sac-compiler-integration.md).

The first line makes choices persistent: a recorded dependency is used without
searching or asking again. A newly registered module with the same name does not
change the result (§7.4.1).

The fallback steps are partly implied. §10.1.2 says that a name unknown to
KnapSaC is assumed to be available through the old system, and is added as a
stray dependency. That entry needs an output location, so the fallback must find
the module first.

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
| Package | Versions and the manifest make it possible to recreate the situation on another machine, as long as **all** dependencies are package modules (§7.4.3). | Depends on the missing details below. |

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
- **Only one candidate.** It is chosen without asking, so the developer cannot
  choose the fallback. The B.8 text does not mention this case and says that a
  search without a choice prints all options. The search output for zero
  candidates is not described either.
- **Order of candidates.** The order is not defined, although the number from
  the first call is used in the second. A change to the registry between the
  calls could make the number refer to another module.
- **How to prompt.** §10.1.2 says that the developer is prompted, and the output
  ends in `>`. Yet B.8 passes the choice in a second call. The thesis does not
  say which program reads the answer, how the caller tells a list from a path,
  or what to do in a non-interactive build.
- **Changing a choice.** The thesis does not describe how to replace a stored
  choice. Removing dependencies is part of the concept, but there is
  [no command for it](command-line-interface.md#operations-without-a-command).
- **Failed lookups.** The thesis does not specify what happens if the fallback
  finds nothing, the stored target is missing, or there are dependency cycles.
- **Output location changes.** §7.4.2 relies on the registry having the new
  output location. The SaC procedure adds a file only if it is not registered,
  and the thesis does not say how an existing entry is updated, or whether `add`
  overwrites it.
- **Package contents are not verified.** §7.1.3 says that a package module
  always behaves the same on every system. The design stores no content hash or
  compiler version, and allows forced pushes. It does not explain how it would
  meet this strong guarantee.
