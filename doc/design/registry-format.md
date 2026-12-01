# Registry format

The registry is a single JSON file on the user's machine. It holds everything
KnapSaC knows about modules, packages and dependencies (thesis §8.1,
pp. 40–43). Appendix A (p. 66) gives a grammar for it.

The grammar and the examples disagree, and the grammar as printed does not
describe valid JSON. **This page follows the examples**, which agree with each
other on the structure. The [differences](#differences-between-the-grammar-and-the-examples)
are listed below. The thesis also warns that the real representation deviates
slightly from §8.1 (§10.4).

**The format from the thesis is only a starting point.** It can change where that
is clearly better, for example by using named fields instead of arrays. The
registry has a **format version**, which the thesis does not have. KnapSaC gives
a clear error for an unknown format, and never overwrites that file. Each choice
is also stored [with its candidates](dependency-resolution.md#resolving-a-module-name).
Step 3D4 in [phase 3](../dev/plan/phase-3.md) designs the format, except for
packages. **The format for packages is not final.** It is designed in
[phase 5](../dev/plan/phase-5.md), which may change the format version. The
examples below do not include these changes yet.

## Top level

An empty registry (Fig. 43):

```json
{
    "packages": {},
    "items": {}
}
```

| Field | Contents | Key |
|---|---|---|
| `packages` | Packages | Absolute path to the package root |
| `items` | Standalone modules and executables | Absolute path to the source file |

Both are JSON objects used as maps, although the text of §8.1 calls them arrays.
Fields that are null or empty are left out (§8.1, p. 41). In the examples, only
the two top-level objects are written when empty.

## Items

| Field | Type | Present | Meaning |
|---|---|---|---|
| `output_path` | string | Always | Output location. Absolute in every example. |
| `identifier` | string | Standalone modules only | Module identifier. **Without it, the entry is an executable.** |
| `dependencies` | object | If not empty | Maps a dependency's identifier to a [dependency entry](#dependency-entries). |

This example combines Figures 44 and 45. The first item is an executable and the
second is a standalone module:

```json
{
    "packages": {},
    "items": {
        "/path/to/source/file/a.src": {
            "output_path": "/path/to/output/dir"
        },
        "/path/to/source/file/mod_a.src": {
            "output_path": "/path/to/output/dir",
            "identifier": "a"
        }
    }
}
```

## Dependency entries

Each entry in `dependencies` is an object with one field. The name of that field
gives the kind of dependency.

| Kind | Value | Thesis |
|---|---|---|
| `Stray` | Array: module identifier, output location | Fig. 49, B.13 |
| `Standalone` | String: source path of the module | Fig. 50, B.14 |
| `Package` | Array: package identifier, module identifier, version | Fig. 51 |

The following `dependencies` object combines the three forms. The thesis shows
each one separately:

```json
{
    "Math": {
        "Stray": ["Math", "/path/to/stray/modules/output/dir"]
    },
    "b": {
        "Standalone": "/path/to/source/file/mod_b.src"
    },
    "x": {
        "Package": ["jcuppen/ks_test_pkg_1", "x", "1.0.0"]
    }
}
```

- `Stray` stores the output location itself, because a stray module has no entry
  of its own. The identifier appears twice as a side effect of the Rust
  serialization library (footnote 45).
- `Standalone` does not store the output location. KnapSaC looks it up under
  `items`, so the dependency stays valid when the output location changes
  (§7.4.2).
- `Package` stores the three values that identify a package module (§7.1.3).

**Consequence of this format:** the map has one entry per identifier, so an item
cannot have two dependencies with the same identifier. This fits SaC, which
allows a module identifier to refer to only one module (§9.2). The thesis does
not discuss it for other languages.

## Packages

| Field | Type | Present | Meaning |
|---|---|---|---|
| `identifier` | string | Always | Package identifier. See [Identity](packages-and-versioning.md#identity). |
| `version` | string | Always | `"MAJOR.MINOR.PATCH"` or `"not_versioned"` |
| `language` | object | Always | How to call the compiler; see below. |
| `remote_location` | string | Optional in the grammar | URL of the remote Git repository. Absent from the B.9 example, before the first upload. |
| `modules` | object | Optional in the grammar | Maps a module identifier to a package module. |

`language` has two string fields: `compiler_command_name` and `output_option`.
[Building modules](packages-and-versioning.md#building-modules) explains how
they are used.

Each value in `modules` is an array with two elements:

1. the module's sub-path, relative to the package root;
2. an object with the module's `identifier` and its `output_path`, which is also
   relative to the package root (Figs. 46 and 48).

From Figure 46:

```json
{
    "packages": {
        "/path/to/knapsac_root/JjMPQ": {
            "identifier": "jcuppen/ks_test_pkg_1",
            "version": "1.0.0",
            "language": {
                "compiler_command_name": "sac2c",
                "output_option": "-o"
            },
            "remote_location": "https://github.com/jcuppen/ks_test_pkg_1",
            "modules": {
                "x": [
                    "x/x.sac",
                    {
                        "identifier": "x",
                        "output_path": "x/output"
                    }
                ]
            }
        }
    },
    "items": {}
}
```

## Rules for a consistent registry

These rules come from the concept in chapter 7 and the commands in Appendix B.
The thesis does not give them as one list.

1. Source paths are unique among items (§7.1.2).
2. A dependency never refers to an executable (§7.1.2, B.14).
3. A package has at least one module (§7.2.1).
4. A package module belongs to one package, and its identifier is unique within
   that package (§7.1.3).
5. Package modules depend only on package modules (§7.1.3).
6. When an item is removed, dependencies on it are removed too (§7.2.1, B.4).
7. When standalone modules become package modules, dependencies on them are
   updated (§7.2.1).

Renaming a module would also require updating the dependencies that refer to it.
The thesis says that `mark-as-module` can rename a module without doing this,
which makes the registry inconsistent (§13.3.1).

## Differences between the grammar and the examples

| Topic | Grammar (Appendix A) | Examples (§8.1, App. B) |
|---|---|---|
| Version | A bare string inside braces, which is not valid JSON | A plain string. §8.1 calls it a "version object". |
| Package dependencies | Missing: only `Stray` and `Standalone` are allowed | `Package` array (Fig. 51) |
| Colon after a key | Missing for packages, package modules and stray dependencies | Present |
| Commas | Missing between repeated entries, in the package-module and stray arrays, and between a package module's fields | Present |
| `module` rule | Defined twice: for package modules and for standalone modules | Two different structures |
| Integers | Uses `UINT_LIT` but defines `U_INT`, as a *positive* integer, which excludes 0 | `1.0.0` contains zeros |
| `modules` | Optional | Always present, except in Fig. 51, which abbreviates the package to `{}`. §7.2.1 requires at least one module. |

## Gaps and contradictions

- **Dependencies of package modules have no format.** §7.1.3 says that package
  modules can have dependencies, and §7.4.3 says that the manifest records them.
  Neither the grammar nor any example has a place for them. The caption of
  Figure 46, "without dependencies", suggests that the field is left out when
  empty, but the thesis never shows it filled in. This must be settled before
  package dependencies can be implemented in full.
- **Key in Figure 50.** The dependency on module `b` has the key `y`. B.14 uses
  `b`, as the design requires, so `y` is probably a mistake.
- **Format version and choices.** It is not decided how the format version and
  the candidates of each choice are stored.
- **Information for packages.** There is no format yet for exact source code, the
  locations of dependencies, or several builds of one package version.
- **File handling.** The thesis does not give the registry's file name or
  location. It does not cover locking, concurrent compilations, atomic writes or
  corrupt files. KnapSaC does not convert older formats before the first release.
  It is not decided how this works after that.
- **Paths.** The commands take absolute paths. The thesis does not cover symbolic
  links, path normalization, or files that were moved. §10.4 only mentions
  implementation quirks related to paths.
