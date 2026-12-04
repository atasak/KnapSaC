//! The files that describe packages: reading and writing `KnapSaC.toml`
//! ([`configuration`]) and `KnapSaC.lock` ([`lock_file`]), and the
//! identifiers ([`identifiers`]) and Git URLs ([`git_url`]) in them.

pub mod configuration;
#[cfg(test)]
mod configuration_test;
pub mod git_url;
#[cfg(test)]
mod git_url_test;
pub mod identifiers;
#[cfg(test)]
mod identifiers_test;
pub mod lock_file;
#[cfg(test)]
mod lock_file_test;
pub(crate) mod toml_reading;
#[cfg(test)]
mod toml_reading_test;
