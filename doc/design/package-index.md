# The package index

> **Outline.** Step 10D7 designs this page.

The package index is one file on the SaC website. It only lists packages and the
locations of their Git repositories. Versions come from the Git tags, and the
code stays in Git. KnapSaC downloads the file and keeps a copy. Dependencies
directly from Git or from a path keep working without the index.

## Decided

- **Each entry gives only a package's name and its Git repository.** One
  repository can hold several packages, and the root `KnapSaC.toml` of each
  commit says where they are (see
  [the configuration file](configuration-file.md#packages)), so a package can
  move between versions. A Git dependency gives the same with `git`.

## To design

- The format of the file, with an example, and its location on the SaC website.
- When KnapSaC downloads it again.
- How a package's identity is kept separate from the location of its repository,
  so that a repository can move.
- How a package is added to the index.
