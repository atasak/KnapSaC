# The package index

> **Outline.** Step 10D7 designs this page.

The package index is one file on the SaC website. It only lists packages and the
locations of their Git repositories. Versions come from the Git tags, and the
code stays in Git. KnapSaC downloads the file and keeps a copy. Dependencies
directly from Git or from a path keep working without the index.

## Decided

- **Each entry gives a Git repository and a path inside it.** One repository can
  hold several packages, each in its own directory with its own
  `KnapSaC.toml`. The path is always present, because the file is generated;
  `.` means the repository's root. A Git dependency gives the same with `git`
  and `git-path` (see [the configuration file](configuration-file.md#dependencies)).

## To design

- The format of the file, with an example, and its location on the SaC website.
- When KnapSaC downloads it again.
- How a package's identity is kept separate from the location of its repository,
  so that a repository can move.
- How a package is added to the index.
