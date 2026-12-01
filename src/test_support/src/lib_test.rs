use crate::{assert_no_repository, changes_clone, TestDir};
use url::Url;

#[test]
fn each_directory_is_new_and_removed() {
    let first = TestDir::new();
    let second = TestDir::new();
    let path = first.path().to_path_buf();

    assert_ne!(first.path(), second.path());
    assert!(path.is_dir());

    drop(first);

    assert!(!path.exists());
    assert!(second.path().is_dir());
}

#[test]
#[should_panic(expected = "test setup: `..` is not a single name")]
fn join_rejects_parent_directory() {
    TestDir::new().join("..");
}

#[test]
#[should_panic(expected = "test setup: `/registry.json` is not a single name")]
fn join_rejects_absolute_path() {
    TestDir::new().join("/registry.json");
}

#[test]
// The setup can fail with a similar message, but not for this directory.
#[should_panic(expected = "/package/nested` is in the repository")]
fn finds_parent_repository() {
    let dir = TestDir::new();
    let nested = dir.repository("package").join("nested");
    std::fs::create_dir(&nested).expect("cannot create the nested directory");

    assert_no_repository(&nested);
}

#[test]
fn recognizes_settings_that_change_a_clone() {
    let url = Url::parse("file:///tmp/remote").unwrap();
    let name = b"url.https://example.com/.insteadof";

    assert!(changes_clone(name, b"file://", &url));
    assert!(changes_clone(name, b"", &url));
    assert!(changes_clone(b"core.worktree", b"/elsewhere", &url));

    assert!(!changes_clone(name, b"https://github.com/", &url));
    assert!(!changes_clone(b"user.name", b"file://", &url));
}
