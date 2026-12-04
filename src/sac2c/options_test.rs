use crate::sac2c::options::{OptionClass, OptionKind, OptionValues, RELEASE, Sac2cOption, TABLE};

/// The pinned source of `sac2c`'s option reading.
const OPTIONS_C: &str = include_str!("../../vendor/sac2c/src/libsac2c/global/options.c");

/// The macros of `getoptions.h` that start an option.
const STARTS: [&str; 5] = [
    "ARGS_FLAG",
    "ARGS_OPTION",
    "ARGS_OPTION_ALLOW_EMPTY",
    "ARGS_OPTION_BEGIN",
    "ARGS_FIXED",
];

/// The names of the options in the text of `AnalyseCommandlineSac2c`, found
/// without the preprocessor, each once.
fn names_in_source() -> Vec<String> {
    let start = OPTIONS_C
        .find("\nAnalyseCommandlineSac2c (")
        .expect("options.c has AnalyseCommandlineSac2c");
    let end = start + OPTIONS_C[start..].find("\n}").unwrap();
    let function = &OPTIONS_C[start..end];
    let mut names: Vec<String> = Vec::new();
    for (position, _) in function.match_indices("ARGS_") {
        let rest = &function[position..];
        let macro_end = rest
            .find(|c: char| c != '_' && !c.is_ascii_uppercase())
            .unwrap();
        if !STARTS.contains(&&rest[..macro_end]) {
            continue;
        }
        let rest = rest[macro_end..].trim_start();
        let Some(rest) = rest.strip_prefix('(') else {
            continue;
        };
        let rest = rest.trim_start().strip_prefix('"').unwrap();
        let name = &rest[..rest.find('"').unwrap()];
        // `-timefreq` is in both branches of an `#ifdef`.
        if !names.iter().any(|known| known == name) {
            names.push(name.to_string());
        }
    }
    names
}

fn find(name: &str) -> &'static Sac2cOption {
    TABLE
        .iter()
        .find(|option| option.name == name)
        .unwrap_or_else(|| panic!("-{name} is in the table"))
}

#[test]
fn the_table_has_every_option_of_sac2c_in_its_order() {
    let names: Vec<&str> = TABLE.iter().map(|option| option.name).collect();
    assert_eq!(names, names_in_source());
}

#[test]
fn the_table_has_the_kind_of_each_option() {
    assert_eq!(find("g").kind, OptionKind::Flag);
    assert_eq!(find("O").kind, OptionKind::Argument);
    assert_eq!(find("check").kind, OptionKind::Argument);
    assert_eq!(find("h").kind, OptionKind::OptionalArgument);
    assert_eq!(find("Xc").kind, OptionKind::Fixed);
}

#[test]
fn the_table_has_the_choices_and_flag_characters() {
    assert_eq!(find("O").values, OptionValues::Any);
    assert_eq!(
        find("mt_bind").values,
        OptionValues::Choices(&["off", "simple", "env", "numa", "socket", "env_pus_string"])
    );
    assert_eq!(find("check").values, OptionValues::Flags("acpgbtmehd"));
    // From `optimize.mac`.
    let OptionValues::Choices(choices) = find("do").values else {
        panic!("-do has choices");
    };
    assert!(choices.starts_with(&["opt", "ls"]), "{choices:?}");
    assert!(choices.ends_with(&["pab", "vab"]), "{choices:?}");
}

#[test]
fn only_d_and_hash_are_debug_options() {
    let debug: Vec<&str> = TABLE
        .iter()
        .filter(|option| option.debug)
        .map(|option| option.name)
        .collect();
    assert_eq!(debug, ["d", "#"]);
    assert_eq!(find("d").class, OptionClass::Debug);
    assert_eq!(find("#").class, OptionClass::Debug);
}

#[test]
fn the_table_has_the_class_of_each_option() {
    assert_eq!(find("O").class, OptionClass::Allowed);
    assert_eq!(find("v").class, OptionClass::OutputOnly);
    assert_eq!(find("o").class, OptionClass::ControlledByKnapsac);
    assert_eq!(find("install").class, OptionClass::Never);
    assert_eq!(find("b").class, OptionClass::StopsBuild);
    assert_eq!(find("runtime").class, OptionClass::Internal);
    assert_eq!(find("I").class, OptionClass::NoEffect);
}

#[test]
fn the_release_is_that_of_the_submodule() {
    assert_eq!(RELEASE, "2.1.0");
}
