//! Stops a build that combines the feature `real-directories` with a test or a
//! development build (see `doc/design/file-access.md`).
//!
//! This file has no dependencies, so that a test can compile it on its own.

#[cfg(all(feature = "real-directories", any(test, doctest, debug_assertions)))]
compile_error!(
    "the feature `real-directories` cannot be combined with tests or a development build; \
     build for real use with `cargo build --release --features real-directories`"
);
