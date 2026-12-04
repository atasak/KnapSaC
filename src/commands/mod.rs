//! The commands of the program, each in its own module, which the program
//! calls after it has read the command line.

pub mod cache;
#[cfg(test)]
mod cache_test;
pub mod init;
#[cfg(test)]
mod init_test;
pub mod update;
