//! What reading `KnapSaC.toml` ([`super::configuration`]), `KnapSaC.lock`
//! ([`super::lock_file`]) and the [settings file](crate::settings) share: the
//! line of a position in the text, and what a value is, for errors.

use std::ops::Range;

use toml_edit::{Item, Value};

/// The line, from 1, where `span` starts in `text`, or `fallback` without a
/// span.
pub(crate) fn line(text: &str, span: Option<Range<usize>>, fallback: usize) -> usize {
    match span {
        Some(span) => {
            let start = span.start.min(text.len());
            1 + text.as_bytes()[..start]
                .iter()
                .filter(|&&byte| byte == b'\n')
                .count()
        }
        None => fallback,
    }
}

/// What an item is, for errors, such as `a table`.
pub(crate) fn describe(item: &Item) -> &'static str {
    match item {
        Item::None => "nothing",
        Item::Table(_) => "a table",
        Item::ArrayOfTables(_) => "a list of tables",
        Item::Value(value) => describe_value(value),
    }
}

/// What a value is, for errors, such as `a string`.
pub(crate) fn describe_value(value: &Value) -> &'static str {
    match value {
        Value::String(_) => "a string",
        Value::Integer(_) => "an integer",
        Value::Float(_) => "a float",
        Value::Boolean(_) => "a boolean",
        Value::Datetime(_) => "a date or time",
        Value::Array(_) => "a list",
        Value::InlineTable(_) => "a table",
    }
}
