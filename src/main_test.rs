use knapsac::file_access::{git_command, run_git};
use knapsac::testing::TestDir;

use super::error_text;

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
    let text = error_text(&error.into());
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
