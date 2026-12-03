use proptest::prelude::*;
use proptest::test_runner::{TestError, TestRunner};

use crate::testing::proptest_config::config;

#[test]
fn regression_files_are_off() {
    assert!(config().failure_persistence.is_none());
}

proptest! {
    #![proptest_config(config())]

    /// A runner with the shared configuration finds a failing input, and
    /// shrinks it to the smallest one.
    #[test]
    fn a_failure_is_shrunk_to_the_smallest_input(limit in 0u32..1000) {
        let mut runner = TestRunner::new(config());
        let result = runner.run(&(0u32..2000), |value| {
            prop_assert!(value < limit);
            Ok(())
        });
        match result {
            Err(TestError::Fail(_, value)) => prop_assert_eq!(value, limit),
            other => prop_assert!(false, "expected a failure, got {:?}", other),
        }
    }
}
