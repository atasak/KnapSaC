use crate::module::Module;
use crate::package::Package;

use knapsac_test_support::{assert_no_repository, TestDir};

#[test]
#[should_panic(expected = "Failed to discover repository @")]
fn test_create_panic_no_repository() {
    let dir = TestDir::new();
    let path = dir.directory("not_a_repository");
    assert_no_repository(&path);

    Package::create(path);
}

#[test]
#[should_panic(expected = "No directory found @")]
fn test_download_panic_missing_directory() {
    let dir = TestDir::new();
    let url = dir.remote("remote", "a.sac", "");
    assert_no_repository(dir.path());

    Package::download(url, dir.join("nonexistent"));
}

#[test]
#[should_panic(expected = "No directory found @")]
fn test_download_panic_file() {
    let dir = TestDir::new();
    let url = dir.remote("remote", "a.sac", "");
    let path = dir.file("file.txt", "hello");
    assert_no_repository(dir.path());

    Package::download(url, path);
}

#[test]
#[should_panic(expected = "StripPrefixError")]
fn test_strip_prefix_panic_outside_package() {
    let dir = TestDir::new();
    let package = Package::create(dir.repository("package"));

    package.strip_prefix(dir.join("other").join("example.txt"));
}

#[test]
#[should_panic(expected = "Module does not point to existing file")]
fn test_add_module_panic_missing_file() {
    let dir = TestDir::new();
    let package = Package::create(dir.repository("package"));

    package.add_module(Module::create("nonexistent.c", None));
}
