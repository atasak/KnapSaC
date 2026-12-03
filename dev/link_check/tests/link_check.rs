//! Runs the program on the example projects in `tests/examples/`, and compares
//! its output with the expected output in `tests/examples/<name>.txt`, in which
//! `{root}` stands for the example's absolute path.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/examples")
}

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_link_check"))
        .args(arguments)
        .output()
        .expect("the program runs")
}

/// Checks the output and exit code of the program on one example.
fn check_example(name: &str, skills: Option<&str>, code: i32) {
    let root = examples().join(name).canonicalize().unwrap();
    let root_text = root.to_str().unwrap();
    let mut arguments = vec![root_text.to_string()];
    if let Some(skills) = skills {
        arguments.extend([
            "--skills".to_string(),
            root.join(skills).display().to_string(),
        ]);
    }
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let output = run(&arguments);
    let expected = std::fs::read_to_string(examples().join(format!("{name}.txt")))
        .unwrap()
        .replace("{root}", root_text);
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
    assert_eq!(output.status.code(), Some(code));
}

#[test]
fn a_project_without_problems_passes() {
    check_example("good", Some("skills"), 0);
}

#[test]
fn every_problem_is_reported() {
    check_example("bad", None, 1);
}

#[test]
fn missing_files_and_folders_are_problems() {
    check_example("empty", None, 1);
}

#[test]
fn skills_are_read_from_the_given_folder() {
    // Without `--skills`, the skills of `good` are not found, because they are
    // not in `.claude/skills`.
    let root = examples().join("good").canonicalize().unwrap();
    let output = run(&[root.to_str().unwrap()]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let missing = format!("{}/.claude/skills:1: no skills to check\n", root.display());
    assert!(stdout.starts_with(&missing), "{stdout}");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn help_is_printed() {
    let output = run(&["--help"]);
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("Checks the project's links."));
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn a_wrong_command_line_exits_with_2() {
    for arguments in [&["--unknown"][..], &["--skills"], &["a", "b"]] {
        let output = run(arguments);
        assert!(String::from_utf8_lossy(&output.stderr).starts_with("error: "));
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
    }
}
