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
`cargo doc --workspace --no-deps --document-private-items`, links it into the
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
