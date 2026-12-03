//! The program of the link check. See the library for what it checks.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
Checks the project's links.

Usage: link_check [<root>] [--skills <folder>]

  <root>             the repository to check (default: the one that contains
                     this program's source)
  --skills <folder>  check the skills in this folder instead of
                     <root>/.claude/skills, for example before they are installed
  -h, --help         print this help

Prints each problem as `path:line: problem`, followed by the totals. Exits with
1 if there are problems, and with 2 if the command line is wrong.";

/// The repository that contains this package, which is two folders down in it.
fn own_repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The path, absolute and with links resolved where it exists.
fn absolute(path: &Path) -> PathBuf {
    path.canonicalize()
        .or_else(|_| std::path::absolute(path).map(|path| link_check::normal(&path)))
        .unwrap_or_else(|_| path.to_path_buf())
}

/// The root and the skills folder from the command line, or the error.
fn arguments() -> Result<Option<(PathBuf, Option<PathBuf>)>, String> {
    let mut root = None;
    let mut skills = None;
    let mut arguments = std::env::args_os().skip(1);
    while let Some(argument) = arguments.next() {
        let text = argument.to_string_lossy();
        if text == "-h" || text == "--help" {
            return Ok(None);
        } else if text == "--skills" {
            let folder = arguments.next().ok_or("--skills needs a folder")?;
            skills = Some(PathBuf::from(folder));
        } else if let Some(folder) = text.strip_prefix("--skills=") {
            skills = Some(PathBuf::from(folder));
        } else if text.starts_with('-') {
            return Err(format!("unknown option: {text}"));
        } else if root.is_none() {
            root = Some(PathBuf::from(argument));
        } else {
            return Err(format!("more than one root: {text}"));
        }
    }
    Ok(Some((root.unwrap_or_else(own_repository), skills)))
}

fn main() -> ExitCode {
    let (root, skills) = match arguments() {
        Ok(Some(found)) => found,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!("error: {error}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let root = absolute(&root);
    let skills = match skills {
        Some(skills) => absolute(&skills),
        None => root.join(".claude/skills"),
    };
    let report = link_check::check(&root, &skills);
    for problem in &report.problems {
        println!("{problem}");
    }
    println!(
        "{} files checked, {} problems",
        report.files,
        report.problems.len()
    );
    if report.problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
