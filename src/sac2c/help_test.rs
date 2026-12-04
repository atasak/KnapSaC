use crate::sac2c::command_line::CommandKind;
use crate::sac2c::help::help;
use crate::sac2c::options::RELEASE;

#[test]
fn the_help_lists_the_options_of_sac2c_by_class() {
    let text = help(CommandKind::Build);
    assert!(text.contains("-t <name>, -target <name>"), "{text}");
    assert!(text.contains("It can be given several times."), "{text}");
    assert!(
        text.contains(&format!("Options of sac2c {RELEASE}")),
        "{text}"
    );
    assert!(text.contains("`knapsac build -h <page>`"), "{text}");
    let after = |heading: &str| -> String {
        let start = text
            .find(&format!("\n{heading}:\n"))
            .unwrap_or_else(|| panic!("{heading}: {text}"));
        let rest = &text[start + heading.len() + 3..];
        rest[..rest.find("\n\n").unwrap_or(rest.len())].to_string()
    };
    let allowed = after("Allowed");
    for option in ["-O", "-check", "-trace", "-tog", "-cppI", "-Xc"] {
        assert!(
            allowed.split_whitespace().any(|w| w == option),
            "{option}: {allowed}"
        );
    }
    for option in ["-t", "-target", "-h", "-help"] {
        assert!(
            !allowed.split_whitespace().any(|w| w == option),
            "{option}: {allowed}"
        );
    }
    assert!(after("Never").split_whitespace().eq(["-install"]));
    assert!(
        after("Debug, only with --debug")
            .split_whitespace()
            .eq(["-d", "-#"])
    );
    for line in text.lines() {
        assert!(line.len() <= 80, "{line}");
    }
    let text = help(CommandKind::Run);
    assert!(!text.contains("several times"), "{text}");
    assert!(help(CommandKind::Debug).contains("Debug, only in a debug build of sac2c"));
}
