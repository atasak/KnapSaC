use super::{
    Class, Kind, Sac2cOption, Values, check_classes, extract_function, merge_debug, parse_records,
    release_of, write_table,
};

fn option(name: &str, kind: Kind, values: Values) -> Sac2cOption {
    Sac2cOption {
        name: name.to_string(),
        kind,
        values,
        debug: false,
    }
}

#[test]
fn extract_function_takes_the_function_up_to_the_brace_at_the_start_of_a_line() {
    let source = "static void\nOther (void)\n{\n}\n\nstatic void\nWanted (int argc)\n{\n    if (x) {\n    }\n}\nstatic int after;\n";
    assert_eq!(
        extract_function(source, "Wanted").unwrap(),
        "Wanted (int argc)\n{\n    if (x) {\n    }\n}\n"
    );
}

#[test]
fn extract_function_names_a_missing_function() {
    let error = extract_function("void Other (void)\n{\n}\n", "Wanted").unwrap_err();
    assert_eq!(error, "sac2c's source has no function Wanted");
}

#[test]
fn parse_records_reads_kinds_choices_and_flags_in_their_order() {
    // The output of the preprocessor, with a line marker and code of a block.
    let expanded = r#"# 1 "options.c"
Analyse (int argc, char *argv[])
{
    @FLAG "g"
    @OPTION "O" @END
    @OPTION "cc" { @CHOICE "ldprog" @CHOICE "ccmod" } @END
    @OPTION "check" { @MASK @FLAG_CHAR 'a' @FLAG_CHAR 'c' @MASK_END } @END
    @OPTION "cppI" { char *tmp = STRcat (" -I @FLAG ", ARG); } @END
    @OPTIONAL "h"
    @FIXED "Xc"
}
"#;
    assert_eq!(
        parse_records(expanded).unwrap(),
        vec![
            option("g", Kind::Flag, Values::Any),
            option("O", Kind::Argument, Values::Any),
            option(
                "cc",
                Kind::Argument,
                Values::Choices(vec!["ldprog".to_string(), "ccmod".to_string()])
            ),
            option("check", Kind::Argument, Values::Flags("ac".to_string())),
            option("cppI", Kind::Argument, Values::Any),
            option("h", Kind::OptionalArgument, Values::Any),
            option("Xc", Kind::Fixed, Values::Any),
        ]
    );
}

#[test]
fn parse_records_keeps_only_the_flags_of_every_mask() {
    let expanded = "@OPTION \"printfunsets\" @MASK @FLAG_CHAR 'a' @FLAG_CHAR 'i' @FLAG_CHAR 'u' @MASK_END @MASK @FLAG_CHAR 'a' @FLAG_CHAR 'u' @MASK_END @END";
    assert_eq!(
        parse_records(expanded).unwrap(),
        vec![option(
            "printfunsets",
            Kind::Argument,
            Values::Flags("au".to_string())
        )]
    );
}

#[test]
fn parse_records_names_an_unknown_macro() {
    let expanded = "@FLAG \"g\"\nARGS_NEW_KIND (\"x\", global.x = TRUE);\n";
    assert_eq!(
        parse_records(expanded).unwrap_err(),
        "the macro ARGS_NEW_KIND in sac2c's AnalyseCommandlineSac2c is not known to KnapSaC's build/getoptions.h"
    );
}

#[test]
fn parse_records_leaves_other_names_alone() {
    // `ARG`, `ARGS_i` and `DBUG_ENTER` are not macros of `getoptions.h`.
    let expanded =
        "DBUG_ENTER (); @OPTION \"E\" { FMGRappendPath (PK_extlib_path, ARG); ARGS_i++; } @END";
    assert_eq!(
        parse_records(expanded).unwrap(),
        vec![option("E", Kind::Argument, Values::Any)]
    );
}

#[test]
fn merge_debug_marks_the_options_that_only_exist_without_dbug_off() {
    let with_debug = vec![
        option("g", Kind::Flag, Values::Any),
        option("#", Kind::Argument, Values::Any),
    ];
    let without_debug = vec![option("g", Kind::Flag, Values::Any)];
    let merged = merge_debug(with_debug, &without_debug).unwrap();
    assert_eq!(
        merged
            .iter()
            .map(|o| (o.name.as_str(), o.debug))
            .collect::<Vec<_>>(),
        vec![("g", false), ("#", true)]
    );
}

#[test]
fn check_classes_gives_the_class_of_each_option_in_the_table_s_order() {
    let table = vec![
        option("g", Kind::Flag, Values::Any),
        option("b", Kind::Argument, Values::Any),
    ];
    let classes = [("b", Class::StopsBuild), ("g", Class::Allowed)];
    assert_eq!(
        check_classes(&table, &classes).unwrap(),
        vec![Class::Allowed, Class::StopsBuild]
    );
}

#[test]
fn check_classes_names_an_option_that_the_list_misses() {
    let table = vec![
        option("g", Kind::Flag, Values::Any),
        option("new", Kind::Flag, Values::Any),
    ];
    assert_eq!(
        check_classes(&table, &[("g", Class::Allowed)]).unwrap_err(),
        "the option -new of sac2c has no class in build/sac2c-options.rs"
    );
}

#[test]
fn check_classes_names_an_option_that_the_table_lacks() {
    let table = vec![option("g", Kind::Flag, Values::Any)];
    assert_eq!(
        check_classes(&table, &[("g", Class::Allowed), ("old", Class::Allowed)]).unwrap_err(),
        "build/sac2c-options.rs lists the option -old, which sac2c's AnalyseCommandlineSac2c does not have"
    );
}

#[test]
fn check_classes_names_an_option_listed_twice() {
    let table = vec![option("g", Kind::Flag, Values::Any)];
    assert_eq!(
        check_classes(&table, &[("g", Class::Allowed), ("g", Class::Never)]).unwrap_err(),
        "build/sac2c-options.rs lists the option -g twice"
    );
}

#[test]
fn release_of_takes_the_release_number_from_git_describe() {
    assert_eq!(release_of("v2.1.0-PuurGeluk").unwrap(), "2.1.0");
    assert_eq!(release_of("v2.1.0-PuurGeluk-327-g0665").unwrap(), "2.1.0");
    assert_eq!(
        release_of("PuurGeluk").unwrap_err(),
        "`git describe --tags` in vendor/sac2c gives no release of sac2c: PuurGeluk"
    );
}

#[test]
fn write_table_writes_one_entry_per_line() {
    let mut debug = option(
        "d",
        Kind::Argument,
        Values::Choices(vec!["treecheck".to_string()]),
    );
    debug.debug = true;
    let table = vec![
        option("check", Kind::Argument, Values::Flags("ac".to_string())),
        debug,
    ];
    let text = write_table(
        "v2.1.0-PuurGeluk",
        "2.1.0",
        &table,
        &[Class::Allowed, Class::Debug],
    );
    assert!(
        text.contains("pub const VERSION: &str = \"v2.1.0-PuurGeluk\";\n"),
        "{text}"
    );
    assert!(
        text.contains("pub const RELEASE: &str = \"2.1.0\";\n"),
        "{text}"
    );
    assert!(text.contains(
        "    Sac2cOption { name: \"check\", kind: OptionKind::Argument, values: OptionValues::Flags(\"ac\"), debug: false, class: OptionClass::Allowed },\n    Sac2cOption { name: \"d\", kind: OptionKind::Argument, values: OptionValues::Choices(&[\"treecheck\"]), debug: true, class: OptionClass::Debug },\n];\n"
    ), "{text}");
}
