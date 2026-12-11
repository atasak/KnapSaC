# Building the docs

The docs are an [mdBook](https://rust-lang.github.io/mdBook/) in `doc/`, with
the `cargo doc` output included as the [API reference](../api.md).

## Setup

```sh
cargo install --locked mdbook mdbook-mermaid
```

## Reading and writing

```sh
dev/scripts/docs.sh
```

This builds the API reference with
`cargo doc --no-deps --document-private-items`, links it into the
book, and serves the book at <http://localhost:3000>. Extra arguments go to
`mdbook` instead of `serve --open`: `dev/scripts/docs.sh build` writes the book
to `target/book/` without a server.

Every change to the book's files under `doc/` rebuilds the book and reloads the
browser. Changes to Rust files are not picked up: run the script again for a
new API reference.

## Diagrams

Diagrams are [Mermaid](https://mermaid.js.org/) blocks (` ```mermaid `), drawn
in the browser. The `mdbook-mermaid` preprocessor marks them, and
`doc/mermaid-init.js` loads Mermaid 11.6.0 from the jsDelivr CDN instead of
keeping a 2.6 MB copy in the repository. The book therefore needs a network
connection to show them. The diagrams take their colors and font from the
current mdBook theme. `doc/mermaid.css` lets a diagram widen past the text
column to the page's width, and scroll sideways when it is wider still.

Use a Mermaid diagram for boxes and arrows. Directory trees, commands and
program output stay in ` ```text ` blocks.

## The API reference

`cargo doc` writes to `target/doc/`. The script links it into the book as
`doc/api`, a symbolic link that Git ignores (`doc/.gitignore`). mdBook copies
it into the book on every build. Without the link, the book builds, but the
links on the API reference page are broken. With a link to a missing directory,
for example after `cargo clean`, mdBook fails, so run the script again.

While `mdbook serve` runs, each change under `target/doc/`, such as a
`cargo doc` in another terminal, rebuilds the book.

The [link check](procedures/all-checks.md) does not check links into
`doc/api/`, because the reference only exists once it has been built.

## Adding a page

Every page must be listed in `doc/SUMMARY.md`. A page that is not listed is not
built, and links to it break.

## The user guide

The *User guide* is the first part of the book, after the introduction, with
its pages in `doc/guide/`. It tells SaC developers how to make and use
packages. The design pages say what KnapSaC does and why; the guide says how to
use it.

- **Its readers** know SaC, C and a shell, but not Cargo. The guide does not
  explain Cargo's terms, and does not mention the thesis or KnapSaC's internals.
- **Each page is a task, by example,** and addresses the reader as "you". The
  guide does not repeat the rules of the design: it shows the common case and
  links to the design page for the details and the errors.
- **The `README.md`** in the repository's root is the way in for users who do
  not read the book: a short description of KnapSaC, how to install it, a quick
  start of a few lines, and a link to the guide.

### Its pages

In this order, in `doc/guide/`:

| Page | Contents |
|---|---|
| *Installing* | KnapSaC with `cargo install --features real-directories` (see [restricted file access](../design/file-access.md#the-feature-real-directories)), and the `sac2c` and `git` it needs; `--sac2c` and `KNAPSAC_SAC2C`. |
| *Your first package* | `knapsac init`, the files it makes, where the SaC sources go, `knapsac build` and `knapsac run`. |
| *The package* | `KnapSaC.toml`, the library and the executables; `cpp-include` for macro files that the SaC files include. |
| *Dependencies* | Dependencies from the package index, from Git with `version`, `branch` or `rev`, and from a path; the lock file and `knapsac update`. |
| *Features* | `[features]` and `default`, `#ifdef` in the SaC files, choosing features with `features`, `default-features = false`, `--features` and `--no-default-features`. That a package's features are the union of what every package asks for, so a feature must only add; and that a feature that adds re-exported names can make them clash in a package that did not ask for it. |
| *Building* | Profiles, options of `sac2c`, `knapsac debug`, `target/` and `knapsac clean`. |
| *C code and build scripts* | The C files of a package, its build script and the libraries for `linkwith`. |
| *The central cache* | What it holds, `knapsac cache list` and `knapsac cache clean`. |
| *Publishing a package* | Versions as Git tags, and adding a package to the index. |

### Its examples

The examples were run with the program, and show its real output. They are run
by hand, as *Tests* in the [work instructions](claude.md#tests) says: in a new
test directory, with `KNAPSAC_TEST_DIR`, and with a test `sac2c` where the
example does not need a real one. The guide leaves out the warning that the
program is built without `real-directories`. Times and paths are shown as the
program printed them. No test checks the guide.

A step that changes what the guide describes updates the guide, and runs its
changed examples again (see *Documentation* in the
[work instructions](claude.md#documentation)).
