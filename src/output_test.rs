use std::process::Command;

use crate::output::{ColorChoice, Output, Verbosity};
use crate::testing::OutputBuffer;

fn output(verbosity: Verbosity, color: bool) -> (Output, OutputBuffer) {
    let buffer = OutputBuffer::default();
    let output = Output::to_writer(verbosity, color, Box::new(buffer.clone()));
    (output, buffer)
}

#[test]
fn a_status_line_starts_with_its_verb() {
    let (output, buffer) = output(Verbosity::Normal, false);
    output.status("Removed", "1204 files, 312.5 MiB");
    assert_eq!(buffer.text(), "Removed 1204 files, 312.5 MiB\n");
}

#[test]
fn a_note_is_a_line_without_a_verb_or_colours() {
    let (output, buffer) = output(Verbosity::Normal, true);
    output.note("Cache: /home/me/.cache/knapsac");
    assert_eq!(buffer.text(), "Cache: /home/me/.cache/knapsac\n");
}

#[test]
fn a_block_is_written_as_it_is_with_a_line_break_at_the_end_also_with_quiet() {
    let (output, buffer) = output(Verbosity::Quiet, true);
    output.block("warning: unused\n  in line 3\n");
    output.block("no line break");
    assert_eq!(
        buffer.text(),
        "warning: unused\n  in line 3\nno line break\n"
    );
}

#[test]
fn quiet_hides_status_lines_but_not_warnings_and_errors() {
    let (output, buffer) = output(Verbosity::Quiet, false);
    output.status("Compiling", "fft");
    output.note("Cache: /c");
    output.running(&Command::new("sac2c"));
    output.warning("removing 12 builds of modules", &["Programs …"]);
    output.error("it failed", &[]);
    assert_eq!(
        buffer.text(),
        "warning: removing 12 builds of modules\n  Programs …\nerror: it failed\n"
    );
}

#[test]
fn a_warning_and_an_error_have_their_details_indented() {
    let (output, buffer) = output(Verbosity::Normal, false);
    output.error(
        "package fft is not in the package index",
        &["matrix depends on fft ^0.3", "To use a package from Git:"],
    );
    output.warning("something", &[]);
    assert_eq!(
        buffer.text(),
        "error: package fft is not in the package index\n  matrix depends on fft ^0.3\n  To use a package from Git:\nwarning: something\n"
    );
}

#[test]
fn verbose_prints_each_command_line() {
    let (output, buffer) = output(Verbosity::Verbose, false);
    let mut command = Command::new("git");
    command.args(["-C", "/tmp/a b", "log", "--format=%H", "it's", ""]);
    output.running(&command);
    output.status("Finished", "in 0.1s");
    assert_eq!(
        buffer.text(),
        "Running git -C '/tmp/a b' log --format=%H 'it'\\''s' ''\nFinished in 0.1s\n"
    );
}

#[test]
fn without_verbose_command_lines_are_left_out() {
    let (output, buffer) = output(Verbosity::Normal, false);
    output.running(&Command::new("git"));
    assert_eq!(buffer.text(), "");
}

#[test]
fn colours_mark_the_verb_warning_and_error() {
    let (output, buffer) = output(Verbosity::Normal, true);
    output.status("Compiling", "fft");
    output.warning("w", &["detail"]);
    output.error("e", &[]);
    assert_eq!(
        buffer.text(),
        "\x1b[1;32mCompiling\x1b[0m fft\n\x1b[1;33mwarning:\x1b[0m w\n  detail\n\x1b[1;31merror:\x1b[0m e\n"
    );
}

#[test]
fn without_colours_there_are_no_escape_codes() {
    let (output, buffer) = output(Verbosity::Verbose, false);
    output.status("Compiling", "fft");
    output.running(&Command::new("sac2c"));
    output.warning("w", &["detail"]);
    output.error("e", &["detail"]);
    assert!(!buffer.text().contains('\x1b'), "{}", buffer.text());
}

#[test]
fn never_and_no_color_give_no_colours() {
    for is_terminal in [false, true] {
        for no_color in [false, true] {
            assert!(!ColorChoice::Never.colors(is_terminal, no_color));
            assert!(ColorChoice::Always.colors(is_terminal, no_color));
        }
        assert!(!ColorChoice::Auto.colors(is_terminal, true));
    }
    assert!(ColorChoice::Auto.colors(true, false));
    assert!(!ColorChoice::Auto.colors(false, false));
}
