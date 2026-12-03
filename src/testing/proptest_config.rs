//! The shared configuration of the property tests.
//!
//! Every property test uses it, with
//! `#![proptest_config(crate::testing::proptest_config::config())]` at the start of its
//! `proptest!` block.

use proptest::test_runner::Config;

/// The configuration of every property test: `proptest`'s defaults, without
/// its regression files.
///
/// `proptest` would otherwise write each failure into a directory
/// `proptest-regressions/` in the source tree. A unit test for the failure
/// replaces that file (see the conventions on tests).
pub(crate) fn config() -> Config {
    Config {
        failure_persistence: None,
        ..Config::default()
    }
}
