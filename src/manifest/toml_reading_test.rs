use toml_edit::{Document, Item, Value};

use crate::manifest::toml_reading::{describe, describe_value, line};

#[test]
fn the_line_is_counted_from_1_up_to_the_start_of_the_span() {
    let text = "a = 1\nb = 2\n\nc = 3\n";
    assert_eq!(line(text, Some(0..1), 9), 1);
    assert_eq!(line(text, Some(6..7), 9), 2);
    assert_eq!(line(text, Some(13..14), 9), 4);
    // A span past the end counts every line of the text.
    assert_eq!(line(text, Some(100..101), 9), 5);
    assert_eq!(line(text, None, 9), 9);
}

#[test]
fn items_and_values_are_described() {
    let document = Document::parse(
        "s = \"x\"\ni = 1\nf = 1.5\nb = true\nd = 1979-05-27\nl = []\nt = {}\n[table]\n[[list]]\n",
    )
    .unwrap();
    let root = document.as_table();
    for (key, expected) in [
        ("s", "a string"),
        ("i", "an integer"),
        ("f", "a float"),
        ("b", "a boolean"),
        ("d", "a date or time"),
        ("l", "a list"),
        ("t", "a table"),
        ("table", "a table"),
        ("list", "a list of tables"),
    ] {
        assert_eq!(describe(&root[key]), expected, "{key}");
        if let Some(value) = root[key].as_value() {
            assert_eq!(describe_value(value), expected, "{key}");
        }
    }
    assert_eq!(describe(&Item::None), "nothing");
    assert_eq!(describe_value(&Value::from("x")), "a string");
}
