# Example

An example project for the tests of the link check. It is not a set of
instructions.

Paths that exist: `doc/page.md`, `doc/page.md#a-heading`, `doc/`,
`doc/other/nested.md`, `doc/diagram.svg` and `CLAUDE.md`.

Inline code that is not a path: `cargo test --locked`, `-x/y.md`,
`/absolute/path.md`, `name.unknown`, `x.md#` and `a b/c.md`.

A [link](doc/page.md#second-part) and one to an
[anchor in this file](#example).
