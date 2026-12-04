//! The commands of the program, each in its own module, which the program
//! calls after it has read the command line.

pub mod build;
#[cfg(test)]
mod build_test;
pub mod cache;
#[cfg(test)]
mod cache_test;
pub mod clean;
#[cfg(test)]
mod clean_test;
pub mod debug;
#[cfg(test)]
mod debug_test;
pub mod init;
#[cfg(test)]
mod init_test;
pub mod run;
#[cfg(test)]
mod run_test;
pub mod update;
