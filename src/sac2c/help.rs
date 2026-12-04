//! The part of the help of `knapsac build`, `run` and `debug` that KnapSaC
//! writes itself, after the options that `clap` describes (see "Help" in
//! `doc/design/sac2c-options.md`).

use super::command_line::{CommandKind, HELP_OPTIONS, TARGET_OPTIONS};
use super::options::{OptionClass, RELEASE, TABLE};

/// The longest line of the [help](help).
const HELP_WIDTH: usize = 80;

/// The part of the help of `command` after KnapSaC's own options: `-t` and
/// the options of `sac2c` from the table by name, grouped by class (see
/// "Help" in `doc/design/sac2c-options.md`).
pub fn help(command: CommandKind) -> String {
    let name = command.name();
    let several = if command == CommandKind::Build {
        "\n          It can be given several times."
    } else {
        ""
    };
    let mut text = format!(
        "Target:\n  -t <name>, -target <name>\n          The target of sac2c, such as seq or mt_pth.{several}\n\n\
         Options of sac2c {RELEASE}, read by prefix as sac2c reads them.\n\
         `knapsac {name} -h <page>` shows a page of sac2c's help, such as `-h opt`.\n"
    );
    let debug = command == CommandKind::Debug;
    let groups = [
        (OptionClass::Allowed, "Allowed"),
        (
            OptionClass::OutputOnly,
            "Output only, left out of the build key",
        ),
        (
            OptionClass::Debug,
            if debug {
                "Debug, only in a debug build of sac2c"
            } else {
                "Debug, only with --debug"
            },
        ),
        (
            OptionClass::ControlledByKnapsac,
            "Controlled by KnapSaC, only in knapsac debug",
        ),
        (
            OptionClass::StopsBuild,
            "Stop or replace the build, only in knapsac debug",
        ),
        (
            OptionClass::Internal,
            "Internal to sac2c, only in knapsac debug",
        ),
        (OptionClass::Never, "Never"),
        (
            OptionClass::NoEffect,
            "No effect; use -cppI for the preprocessor's include path",
        ),
    ];
    for (class, heading) in groups {
        text.push_str(&format!("\n{heading}:\n"));
        let mut line = String::new();
        for option in TABLE.iter().filter(|option| {
            option.class == class
                && !TARGET_OPTIONS.contains(&option.name)
                && !HELP_OPTIONS.contains(&option.name)
        }) {
            let word = format!("-{}", option.name);
            if !line.is_empty() && line.len() + 1 + word.len() > HELP_WIDTH {
                text.push_str(&line);
                text.push('\n');
                line.clear();
            }
            if line.is_empty() {
                line.push_str("  ");
            } else {
                line.push(' ');
            }
            line.push_str(&word);
        }
        text.push_str(&line);
        text.push('\n');
    }
    text
}
