//! The link check: every relative link in the project's Markdown points to a
//! file that exists, and to a heading that exists in it.
//!
//! It checks the Markdown in `doc/`, the root `CLAUDE.md` and, if there is one,
//! `README.md`. It reads them with `pulldown-cmark`, with the same version and
//! options as mdBook 0.5.4, which builds the book. `#section` anchors are
//! compared with the ids that mdBook gives the headings and the terms of
//! definition lists, and with the `id` or `name` of `<a>` tags. Code, HTML and
//! HTML comments are skipped. It also checks:
//!
//! - **Paths in backticks** in `CLAUDE.md` and the skills, from the repository
//!   root. In `CLAUDE.md`, inline code is a path if all of it consists of
//!   letters, digits, `_`, `.`, `-` and `/`, and it contains a `/` or is a file
//!   name with one of the extensions `cjs`, `js`, `json`, `lock`, `md`, `py`,
//!   `rs`, `sh`, `toml`, `txt`, `yaml` and `yml`. It must not start with `-` or
//!   `/`, and can end with a `#section`. Paths in longer commands are not
//!   checked. In the skills (`.claude/skills/`), only paths like `doc/dev/x.md`
//!   are. Every skill must name at least one, except those of other tools, such
//!   as `graft`.
//! - **Unsupported links:** links and images with a title or with their target
//!   in angle brackets (`[x](<y.md>)`), and reference links and their
//!   definitions. Use `[x](y.md)` instead. `[x]` alone is only a reference link
//!   if the page defines `x`. `[x][y]` and `[x][]` are always reported, because
//!   otherwise a missing definition would not be found. `<https://...>` is
//!   allowed: it is always an external address, and those are not checked.
//! - **`doc/SUMMARY.md`** links to every other page in `doc/`. mdBook builds the
//!   book outside `doc/`, so there are no generated pages to leave out.
//! - **Skills of procedures:** each page in `doc/dev/procedures/` has a skill
//!   with the same name. It names that page, and no other procedure. Other
//!   skills may name any page.
//! - **Not checked:** links into `doc/api/`, the API reference. It is a link to
//!   `cargo doc`'s output, which only exists once it has been built.
//!
//! Missing files or folders that should be checked are problems too, so a
//! check that finds nothing to read never passes.

mod check;
#[cfg(test)]
mod check_test;
mod markdown;
#[cfg(test)]
mod markdown_test;

pub use check::{Report, check, normal};
pub use markdown::{Item, Page, id_from_content, options, parse, unique_id};
