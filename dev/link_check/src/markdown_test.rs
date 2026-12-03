use std::collections::HashSet;

use crate::markdown::*;

fn items(text: &str) -> Vec<(usize, Item)> {
    parse(text).items
}

fn anchors(text: &str) -> Vec<String> {
    let mut anchors: Vec<String> = parse(text).anchors.into_iter().collect();
    anchors.sort();
    anchors
}

fn link(line: usize, destination: &str) -> (usize, Item) {
    (line, Item::Link(destination.to_string()))
}

fn unsupported(line: usize, problem: &str) -> (usize, Item) {
    (line, Item::Unsupported(problem.to_string()))
}

#[test]
fn ids_are_made_as_mdbook_makes_them() {
    // The examples of mdBook's own tests.
    assert_eq!(
        id_from_content("`--passes`: add more rustdoc passes"),
        "--passes-add-more-rustdoc-passes"
    );
    assert_eq!(
        id_from_content("Method-call 🐙 expressions \u{1f47c}"),
        "method-call--expressions-"
    );
    assert_eq!(id_from_content("_-_12345"), "_-_12345");
    assert_eq!(id_from_content("中文"), "中文");
    let mut used = HashSet::new();
    assert_eq!(unique_id("Über", &mut used), "Über");
    assert_eq!(unique_id("Über", &mut used), "Über-1");
    assert_eq!(unique_id("Über", &mut used), "Über-2");
}

#[test]
fn headings_get_the_ids_of_mdbook() {
    let text = "\
# The *first* `code` [link](x.md)
## Same
## Same
## Same-1
## Given {#given}
## Given
## Don't -- stop...
## Image ![alt text](i.png) here
Setext
heading
=======
Term
: Its definition
";
    assert_eq!(
        anchors(text),
        [
            "dont--stop",
            "given",
            "image--here",
            "same",
            "same-1",
            "same-1-1",
            "setext-heading",
            "term",
            "the-first-code-link",
        ]
    );
}

#[test]
fn an_explicit_id_is_not_counted_as_used() {
    // mdBook leaves a given id out of the ids in use, so the next heading
    // with that text gets the same id, not `x-1`.
    assert_eq!(anchors("## A {#x}\n## X\n"), ["x"]);
}

#[test]
fn html_anchors_are_found() {
    let text = "<a id=\"block\"></a>\n\nText <a name=\"inline\"></a>.\n\n<div>\n<a\nid=\"split\">\n</div>\n";
    assert_eq!(anchors(text), ["block", "inline", "split"]);
}

#[test]
fn links_and_images_are_found_with_their_line() {
    let text = "Text [a](a.md#x)\nand ![b](b.png) and [c\nd](c.md).\n";
    assert_eq!(
        items(text),
        [
            link(1, "a.md#x"),
            (2, Item::Image("b.png".to_string())),
            link(3, "c.md"),
        ]
    );
}

#[test]
fn code_is_found_but_not_links_in_code() {
    let text = "`a/b.md` and `` x ` y ``\n\n```\n[x](missing.md)\n```\n\n    [y](missing.md)\n\n<!-- [z](missing.md) -->\n";
    assert_eq!(
        items(text),
        [
            (1, Item::Code("a/b.md".to_string())),
            (1, Item::Code("x ` y".to_string())),
        ]
    );
}

#[test]
fn links_in_lists_quotes_and_tables_are_found() {
    let text = "- [a](a.md)\n  > [b](b.md)\n\n| x | y |\n|---|---|\n| [c](c.md) | `d\\|e` |\n";
    assert_eq!(
        items(text),
        [
            link(1, "a.md"),
            link(2, "b.md"),
            link(6, "c.md"),
            (6, Item::Code("d|e".to_string())),
        ]
    );
}

#[test]
fn titles_and_angle_brackets_are_unsupported() {
    let text = "[a](a.md \"t\")\n[b](<b.md>)\n![c](<c.png> 'u')\n";
    assert_eq!(
        items(text),
        [
            unsupported(1, "link with a title: a.md"),
            unsupported(2, "link in angle brackets: <b.md>"),
            unsupported(3, "link with a title: <c.png>"),
            unsupported(3, "link in angle brackets: <c.png>"),
        ]
    );
}

#[test]
fn autolinks_are_allowed() {
    assert_eq!(items("<https://example.com> and <a@example.com>\n"), []);
}

#[test]
fn reference_links_and_definitions_are_unsupported() {
    let text = "\
[x] and [x][] and [Text][X] and ![x]
[no definition] [n][] [n][m]
[^c] and [][m]
[x][y](z.md)

[X]: x.md \"title\"

[^c]: A footnote.
";
    assert_eq!(
        items(text),
        [
            unsupported(1, "reference link: [x]"),
            unsupported(1, "reference link: [x][]"),
            unsupported(1, "reference link: [Text][X]"),
            unsupported(1, "reference link: [x]"),
            unsupported(2, "reference link: [n][]"),
            unsupported(2, "reference link: [n][m]"),
            link(4, "z.md"),
            unsupported(6, "definition of a reference link: [X]"),
        ]
    );
}

#[test]
fn a_reference_over_two_lines_is_shown_on_one() {
    let text = "[some\ntext][missing]\n";
    assert_eq!(
        items(text),
        [unsupported(2, "reference link: [some text][missing]")]
    );
}
