//! KnapSaC, a package manager and build system for Single Assignment C (SaC).
//!
//! This library contains everything that KnapSaC does. The program `knapsac`
//! only reads the command line and the environment, calls the library, and
//! prints the results and errors.

#[cfg(test)]
mod proptest_config;
#[cfg(test)]
mod proptest_config_test;
