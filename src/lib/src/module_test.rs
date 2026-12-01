use crate::module::Module;

use knapsac_test_support::TestDir;

#[test]
#[should_panic(expected = "Path is absolute")]
fn test_create_panic_absolute_path() {
    let dir = TestDir::new();

    Module::create(dir.join("a.sac"), Some("a".to_string()));
}
