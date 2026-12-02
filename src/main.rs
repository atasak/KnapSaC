//! The program `knapsac`: reads the command line, calls the library and prints
//! the results.

use clap::Parser;

/// A package manager and build system for Single Assignment C (SaC).
#[derive(Parser)]
#[command(name = "knapsac", about, arg_required_else_help = true)]
struct Cli {}

fn main() {
    Cli::parse();
}
