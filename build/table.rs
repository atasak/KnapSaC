//! The functions of `build.rs` that make the table of `sac2c`'s options (see
//! "The table" in `doc/design/sac2c-options.md`). They only work on text, so
//! that the library's tests can run them too, without a C compiler or the
//! submodule.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

/// The class of an option, as `build/sac2c-options.rs` gives it. The names
/// are those of `knapsac::sac2c::options::OptionClass`, which the written
/// table uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Allowed,
    OutputOnly,
    Debug,
    ControlledByKnapsac,
    Never,
    StopsBuild,
    Internal,
    NoEffect,
}

/// How an option takes its argument. The names are those of
/// `knapsac::sac2c::options::OptionKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `ARGS_FLAG`: no argument, matched exactly.
    Flag,
    /// `ARGS_OPTION` and `ARGS_OPTION_BEGIN`: an argument, joined to the
    /// option or in the next word.
    Argument,
    /// `ARGS_OPTION_ALLOW_EMPTY`: like `Argument`, but the argument may be
    /// missing.
    OptionalArgument,
    /// `ARGS_FIXED`: matched exactly, with the next word as its argument.
    Fixed,
}

/// Which arguments an option accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Values {
    /// Any argument, or none.
    Any,
    /// One of these words (`ARG_CHOICE`).
    Choices(Vec<String>),
    /// Any of these characters (`ARG_FLAGMASK`).
    Flags(String),
}

/// An option as the function `AnalyseCommandlineSac2c` reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sac2cOption {
    /// The name without the dash.
    pub name: String,
    pub kind: Kind,
    pub values: Values,
    /// Whether the option exists only without `DBUG_OFF`.
    pub debug: bool,
}

/// The file with the classes, for messages.
const CLASSES_FILE: &str = "build/sac2c-options.rs";

/// Takes the function `name` out of a C source file, by its text: from the
/// line that starts with its name to the first line after it that starts with
/// `}`.
pub fn extract_function(source: &str, name: &str) -> Result<String, String> {
    let lines: Vec<&str> = source.lines().collect();
    let start = lines
        .iter()
        .position(|line| {
            line.strip_prefix(name)
                .is_some_and(|rest| rest.starts_with([' ', '(']))
        })
        .ok_or_else(|| format!("sac2c's source has no function {name}"))?;
    let end = lines[start..]
        .iter()
        .position(|line| line.starts_with('}'))
        .ok_or_else(|| format!("the function {name} in sac2c's source has no end"))?;
    let mut function = lines[start..=start + end].join("\n");
    function.push('\n');
    Ok(function)
}

/// A token of the preprocessor's output.
#[derive(Debug, PartialEq, Eq)]
enum Token {
    /// A record of KnapSaC's `getoptions.h`, such as `@FLAG`, without the `@`.
    Record(String),
    Identifier(String),
    /// A string literal, without its quotes and escapes.
    Str(String),
    /// A character literal, without its quotes and escapes.
    Char(char),
    Other,
}

/// Splits the preprocessor's output into tokens, without its line markers.
fn tokens(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    let mut line_start = true;
    while let Some(c) = chars.next() {
        match c {
            '\n' => {
                line_start = true;
                continue;
            }
            c if c.is_whitespace() => continue,
            '#' if line_start => while chars.next_if(|&c| c != '\n').is_some() {},
            '"' | '\'' => {
                let mut literal = String::new();
                while let Some(next) = chars.next() {
                    match next {
                        '\\' => literal.extend(chars.next()),
                        next if next == c => break,
                        next => literal.push(next),
                    }
                }
                tokens.push(if c == '"' {
                    Token::Str(literal)
                } else {
                    let mut literal = literal.chars();
                    match (literal.next(), literal.next()) {
                        (Some(c), None) => Token::Char(c),
                        _ => Token::Other,
                    }
                });
            }
            c if c == '@' || c == '_' || c.is_ascii_alphabetic() => {
                let mut word = String::new();
                if c != '@' {
                    word.push(c);
                }
                while let Some(next) = chars.next_if(|&c| c == '_' || c.is_ascii_alphanumeric()) {
                    word.push(next);
                }
                tokens.push(if c == '@' {
                    Token::Record(word)
                } else {
                    Token::Identifier(word)
                });
            }
            _ => tokens.push(Token::Other),
        }
        line_start = false;
    }
    tokens
}

/// Whether an identifier that is left in the preprocessor's output is a macro
/// of `getoptions.h` that KnapSaC's version does not define: `ARGS_` or
/// `ARG_` followed by capitals, such as `ARGS_NEW`.
fn is_unknown_macro(identifier: &str) -> bool {
    let rest = identifier
        .strip_prefix("ARGS_")
        .or_else(|| identifier.strip_prefix("ARG_"));
    rest.is_some_and(|rest| {
        rest.starts_with(|c: char| c.is_ascii_uppercase())
            && rest
                .chars()
                .all(|c| c == '_' || c.is_ascii_uppercase() || c.is_ascii_digit())
    })
}

/// Reads the options from the preprocessor's output of
/// `AnalyseCommandlineSac2c` with KnapSaC's `getoptions.h`, in their order.
/// Every option is marked as not a debug option.
pub fn parse_records(expanded: &str) -> Result<Vec<Sac2cOption>, String> {
    let mut options: Vec<Sac2cOption> = Vec::new();
    // The option between `@OPTION` and `@END`, by its index.
    let mut open: Option<usize> = None;
    // The characters of the `@MASK` that is open.
    let mut mask: Option<String> = None;
    let mut tokens = tokens(expanded).into_iter();
    while let Some(token) = tokens.next() {
        let record = match token {
            Token::Identifier(name) if is_unknown_macro(&name) => {
                return Err(format!(
                    "the macro {name} in sac2c's AnalyseCommandlineSac2c is not known to KnapSaC's build/getoptions.h"
                ));
            }
            Token::Record(record) => record,
            _ => continue,
        };
        let mut string = || match tokens.next() {
            Some(Token::Str(string)) => Ok(string),
            _ => Err(format!("@{record} without a string")),
        };
        match record.as_str() {
            "FLAG" | "OPTIONAL" | "FIXED" | "OPTION" => {
                let name = string()?;
                if let Some(index) = open {
                    return Err(format!(
                        "the option -{name} is inside the block of -{}",
                        options[index].name
                    ));
                }
                let kind = match record.as_str() {
                    "FLAG" => Kind::Flag,
                    "OPTIONAL" => Kind::OptionalArgument,
                    "FIXED" => Kind::Fixed,
                    _ => {
                        open = Some(options.len());
                        Kind::Argument
                    }
                };
                options.push(Sac2cOption {
                    name,
                    kind,
                    values: Values::Any,
                    debug: false,
                });
            }
            "END" => {
                if open.take().is_none() {
                    return Err("ARGS_OPTION_END without ARGS_OPTION_BEGIN".to_string());
                }
            }
            "CHOICE" => {
                let choice = string()?;
                let index = open.ok_or_else(|| format!("the choice {choice} outside an option"))?;
                let option = &mut options[index];
                match &mut option.values {
                    Values::Any => option.values = Values::Choices(vec![choice]),
                    Values::Choices(choices) => choices.push(choice),
                    Values::Flags(_) => {
                        return Err(format!("-{} has both choices and flags", option.name));
                    }
                }
            }
            "MASK" => {
                if open.is_none() {
                    return Err("ARG_FLAGMASK_BEGIN outside an option".to_string());
                }
                mask = Some(String::new());
            }
            "FLAG_CHAR" => {
                let (Some(Token::Char(c)), Some(mask)) = (tokens.next(), mask.as_mut()) else {
                    return Err(
                        "ARG_FLAGMASK without a character, or outside a flag mask".to_string()
                    );
                };
                mask.push(c);
            }
            "MASK_END" => {
                let (Some(index), Some(flags)) = (open, mask.take()) else {
                    return Err("ARG_FLAGMASK_END without ARG_FLAGMASK_BEGIN".to_string());
                };
                let option = &mut options[index];
                // `sac2c` checks every character against each mask, so only
                // the characters of every mask are accepted.
                match &option.values {
                    Values::Any => option.values = Values::Flags(flags),
                    Values::Flags(earlier) => {
                        option.values =
                            Values::Flags(earlier.chars().filter(|&c| flags.contains(c)).collect());
                    }
                    Values::Choices(_) => {
                        return Err(format!("-{} has both choices and flags", option.name));
                    }
                }
            }
            _ => return Err(format!("unknown record @{record} of build/getoptions.h")),
        }
    }
    if let Some(index) = open {
        return Err(format!("the block of -{} has no end", options[index].name));
    }
    let mut seen = HashSet::new();
    for option in &options {
        if !seen.insert(&option.name) {
            return Err(format!(
                "the option -{} is twice in sac2c's AnalyseCommandlineSac2c",
                option.name
            ));
        }
    }
    Ok(options)
}

/// Marks the options of `with_debug`, read without `DBUG_OFF`, that
/// `without_debug`, read with it, does not have as debug options.
pub fn merge_debug(
    mut with_debug: Vec<Sac2cOption>,
    without_debug: &[Sac2cOption],
) -> Result<Vec<Sac2cOption>, String> {
    let release: HashSet<&str> = without_debug.iter().map(|o| o.name.as_str()).collect();
    let all: HashSet<String> = with_debug.iter().map(|o| o.name.clone()).collect();
    if let Some(option) = without_debug.iter().find(|o| !all.contains(&o.name)) {
        return Err(format!(
            "the option -{} of sac2c exists only with DBUG_OFF",
            option.name
        ));
    }
    for option in &mut with_debug {
        option.debug = !release.contains(option.name.as_str());
    }
    Ok(with_debug)
}

/// The class of each option of the table, in its order, from the list of
/// `build/sac2c-options.rs`. Fails, naming the options, if the table has an
/// option that the list does not hold, or the list holds an option that the
/// table does not have, or one twice.
pub fn check_classes(
    table: &[Sac2cOption],
    classes: &[(&str, Class)],
) -> Result<Vec<Class>, String> {
    let mut errors = Vec::new();
    let mut by_name = HashMap::new();
    for &(name, class) in classes {
        if by_name.insert(name, class).is_some() {
            errors.push(format!("{CLASSES_FILE} lists the option -{name} twice"));
        }
    }
    let names: HashSet<&str> = table.iter().map(|o| o.name.as_str()).collect();
    for option in table {
        if !by_name.contains_key(option.name.as_str()) {
            errors.push(format!(
                "the option -{} of sac2c has no class in {CLASSES_FILE}",
                option.name
            ));
        }
    }
    for &(name, _) in classes {
        if !names.contains(name) {
            errors.push(format!(
                "{CLASSES_FILE} lists the option -{name}, which sac2c's AnalyseCommandlineSac2c does not have"
            ));
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    Ok(table.iter().map(|o| by_name[o.name.as_str()]).collect())
}

/// The release number in the output of `git describe --tags`, such as `2.1.0`
/// in `v2.1.0-PuurGeluk` or `v2.1.0-PuurGeluk-327-g0665`.
pub fn release_of(describe: &str) -> Result<String, String> {
    let release = describe
        .strip_prefix('v')
        .and_then(|rest| rest.split('-').next())
        .filter(|release| {
            release.split('.').count() == 3
                && release
                    .split('.')
                    .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
        });
    release.map(str::to_string).ok_or_else(|| {
        format!("`git describe --tags` in vendor/sac2c gives no release of sac2c: {describe}")
    })
}

/// The Rust source of the table, `sac2c_options.rs`, which
/// `knapsac::sac2c::options` takes in with `include!`.
pub fn write_table(
    version: &str,
    release: &str,
    table: &[Sac2cOption],
    classes: &[Class],
) -> String {
    let mut text = String::new();
    let _ = writeln!(text, "// Written by build.rs from sac2c {version}.");
    let _ = writeln!(
        text,
        "/// The version of `sac2c` whose options are in the table, from `git describe --tags`.\npub const VERSION: &str = {version:?};"
    );
    let _ = writeln!(
        text,
        "/// The release number of [`VERSION`].\npub const RELEASE: &str = {release:?};"
    );
    let _ = writeln!(
        text,
        "/// Every option of `sac2c`, in the order of its source.\npub const TABLE: &[Sac2cOption] = &["
    );
    for (option, class) in table.iter().zip(classes) {
        let values = match &option.values {
            Values::Any => "OptionValues::Any".to_string(),
            Values::Choices(choices) => format!("OptionValues::Choices(&{choices:?})"),
            Values::Flags(flags) => format!("OptionValues::Flags({flags:?})"),
        };
        let _ = writeln!(
            text,
            "    Sac2cOption {{ name: {:?}, kind: OptionKind::{:?}, values: {values}, debug: {}, class: OptionClass::{class:?} }},",
            option.name, option.kind, option.debug
        );
    }
    text.push_str("];\n");
    text
}

#[cfg(test)]
#[path = "table_test.rs"]
mod table_test;
