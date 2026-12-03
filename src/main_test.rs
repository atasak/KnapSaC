use knapsac::file_access::git::git_command;
use knapsac::git::run_git;
use knapsac::output::{Output, Verbosity};
use knapsac::project::find_project;
use knapsac::testing::{OutputBuffer, TestDir};

use super::report;

fn reported(error: knapsac::Error) -> String {
    let buffer = OutputBuffer::default();
    let output = Output::to_writer(Verbosity::Quiet, false, Box::new(buffer.clone()));
    report(&output, &error);
    buffer.text()
}

#[test]
fn a_failed_git_gives_one_error_line_with_its_output_indented() {
    let dir = TestDir::new();
    let repository = dir.repository("repository", &[]);
    let error = run_git(
        git_command()
            .env("LC_ALL", "C")
            .arg("-C")
            .arg(&repository)
            .args([
                "rev-parse",
                "--verify",
                "--end-of-options",
                "no-such-branch",
            ]),
    )
    .unwrap_err();
    let text = reported(error.into());
    let mut lines = text.lines();
    let first = lines.next().unwrap();
    assert!(first.starts_with("error: `git "), "{text}");
    assert!(first.ends_with(")"), "{text}");
    let rest: Vec<_> = lines.collect();
    assert!(!rest.is_empty(), "{text}");
    for line in &rest {
        assert!(line.starts_with("  "), "{text}");
    }
    assert!(rest.iter().any(|line| line.contains("fatal:")), "{text}");
}

#[test]
fn a_missing_project_suggests_knapsac_init() {
    let dir = TestDir::new();
    let error = find_project(dir.path()).unwrap_err();
    assert_eq!(
        reported(error.into()),
        format!(
            "error: could not find `KnapSaC.toml` in `{}` or any parent directory\n  To make this directory into a new project, run `knapsac init`.\n",
            dir.path().display()
        )
    );
}

#[test]
fn the_causes_follow_the_details() {
    let dir = TestDir::new();
    let error = knapsac::file_access::read(&dir.join("missing")).unwrap_err();
    let text = reported(error.into());
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(lines[0].starts_with("error: cannot read `"), "{text}");
    assert!(lines[1].starts_with("  No such file"), "{text}");
}
