extern crate core;

pub mod dependency;
pub mod module;
pub mod package;
pub mod registry;

mod manifest;
mod utils;

#[cfg(test)]
mod module_test;
#[cfg(test)]
mod package_test;
#[cfg(test)]
mod registry_test;
