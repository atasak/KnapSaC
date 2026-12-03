use std::path::Path;

use crate::check::*;

#[test]
fn normal_removes_dots_without_the_file_system() {
    assert_eq!(normal(Path::new("/a/./b/../c")), Path::new("/a/c"));
    assert_eq!(normal(Path::new("/a/b/../../..")), Path::new("/"));
    assert_eq!(normal(Path::new("../a/../../b")), Path::new("../../b"));
    assert_eq!(normal(Path::new("a/b/")), Path::new("a/b"));
}

#[test]
fn claude_paths_are_recognized() {
    for path in ["doc/dev/claude.md", "dev/", "x.toml", "a/b.md#part", "-x/y"] {
        assert!(CLAUDE_PATH.is_match(path), "{path}");
    }
    for path in [
        "cargo test",
        "x.unknown",
        "/abs/path",
        "a.md#",
        "git -C a/b",
    ] {
        assert!(!CLAUDE_PATH.is_match(path), "{path}");
    }
}

#[test]
fn skill_paths_are_recognized() {
    for path in ["doc/dev/x.md", "a/b.md#c"] {
        assert!(SKILL_PATH.is_match(path), "{path}");
    }
    for path in ["x.md", "doc/dev/", "doc/x.py", "see doc/x.md"] {
        assert!(!SKILL_PATH.is_match(path), "{path}");
    }
}

#[test]
fn external_links_are_recognized() {
    for link in ["https://x", "MAILTO:a@b", "/abs", "a+b:c"] {
        assert!(EXTERNAL.is_match(link), "{link}");
    }
    for link in ["a.md", "./a.md", "1a:b", ""] {
        assert!(!EXTERNAL.is_match(link), "{link}");
    }
}
