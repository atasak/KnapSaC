use crate::registry::Registry;

use knapsac_test_support::{assert_no_repository, TestDir};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

fn empty_registry(location: PathBuf) -> Registry {
    Registry {
        location,
        packages: HashSet::new(),
    }
}

#[test]
fn test_save() {
    let dir = TestDir::new();
    let path = dir.join("registry.json");
    assert!(!path.exists());

    assert_eq!(empty_registry(path.clone()).save(), Ok(()));

    assert_eq!(fs::read_to_string(path).unwrap(), r#"{"packages":[]}"#);
}

#[test]
/// When [`Registry`]'s `location` points to an existing file, overwrite it.
fn test_save_overwrite() {
    let dir = TestDir::new();
    let path = dir.file("registry.json", "hello");

    assert_eq!(empty_registry(path.clone()).save(), Ok(()));

    assert_eq!(fs::read_to_string(path).unwrap(), r#"{"packages":[]}"#);
}

#[test]
/// Should fail when [`Registry`]'s `location` does not point to a JSON file
fn test_save_not_json() {
    let dir = TestDir::new();
    let path = dir.file("registry.txt", "test");

    assert_eq!(
        empty_registry(path.clone()).save(),
        Err("Path does not point to a JSON file")
    );

    assert_eq!(fs::read_to_string(path).unwrap(), "test");
}

#[test]
/// Should fail when [`Registry`]'s `location` points to a directory
fn test_save_directory() {
    let dir = TestDir::new();
    let path = dir.directory("registry");

    assert_eq!(
        empty_registry(path.clone()).save(),
        Err("Path does not point to a file")
    );

    assert!(path.is_dir());
}

#[test]
/// Should fail when [`Registry`]'s `location` is a relative path.
/// `save` checks this before it writes anything.
fn test_save_relative() {
    let registry = empty_registry(PathBuf::from("./registry.json"));

    assert_eq!(registry.save(), Err("Path is relative"));
}

#[test]
#[should_panic(expected = "No registry found @")]
fn test_load_panic_missing_file() {
    let dir = TestDir::new();

    Registry::load(dir.join("nonexistent.json"));
}

#[test]
#[should_panic(expected = "Error(\"expected value\", line: 1, column: 1)")]
fn test_load_panic_not_json() {
    let dir = TestDir::new();
    let path = dir.file("registry.txt", "hello");

    Registry::load(path);
}

#[test]
#[should_panic(expected = "Error(\"EOF while parsing an object\"")]
fn test_load_panic_invalid_json() {
    let dir = TestDir::new();
    let path = dir.file("invalid.json", "{");

    Registry::load(path);
}

#[test]
#[should_panic(expected = "invalid type: integer `12`, expected a sequence")]
fn test_load_panic_not_a_registry() {
    let dir = TestDir::new();
    let path = dir.file("invalid.json", r#"{ "packages": 12 }"#);

    Registry::load(path);
}

#[test]
#[should_panic(expected = "Failed to discover repository @")]
fn test_get_by_local_location_panic_no_repository() {
    let dir = TestDir::new();
    let registry = Registry::initialize(dir.join("registry.json"));
    let path = dir.directory("not_a_repository");
    assert_no_repository(&path);

    registry.get_by_local_location(path);
}
