//! Makes the table of `sac2c`'s options from its source code in the submodule
//! `vendor/sac2c/`, and writes it to `OUT_DIR` as `sac2c_options.rs` (see "The
//! table" in `doc/design/sac2c-options.md`). The functions that work on text
//! are in `build/table.rs`, so that the library's tests can run them.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};

#[path = "build/table.rs"]
mod table;

use table::Class::{self, *};

/// The class of every option of the table (see "The classes" in
/// `doc/design/sac2c-options.md`).
const CLASSES: &[(&str, Class)] = &include!("build/sac2c-options.rs");

/// The function of `sac2c` that reads its options.
const FUNCTION: &str = "AnalyseCommandlineSac2c";

fn main() {
    if let Err(message) = run() {
        eprintln!("error: {message}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let root =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").ok_or("CARGO_MANIFEST_DIR is not set")?);
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?);
    let sac2c = root.join("vendor/sac2c");
    let global = sac2c.join("src/libsac2c/global");
    let stdopt = sac2c.join("src/libsac2c/stdopt");
    let options_c = global.join("options.c");
    for path in [
        root.join("build/table.rs"),
        root.join("build/getoptions.h"),
        root.join("build/sac2c-options.rs"),
        options_c.clone(),
        global.join("flags.mac"),
        stdopt.join("optimize.mac"),
    ] {
        println!("cargo::rerun-if-changed={}", path.display());
    }

    let source = fs::read_to_string(&options_c).map_err(|error| {
        format!(
            "cannot read {}: {error}\n  Is the submodule checked out? Run `git submodule update --init`.",
            options_c.display()
        )
    })?;
    let function = table::extract_function(&source, FUNCTION)?;
    let c_file = out.join("analyse_commandline_sac2c.c");
    fs::write(&c_file, format!("#include \"getoptions.h\"\n{function}"))
        .map_err(|error| format!("cannot write {}: {error}", c_file.display()))?;
    let includes = [root.join("build"), global, stdopt];
    let with_debug = table::parse_records(&expand(&c_file, &includes, false)?)?;
    let without_debug = table::parse_records(&expand(&c_file, &includes, true)?)?;
    let options = table::merge_debug(with_debug, &without_debug)?;
    let classes = table::check_classes(&options, CLASSES)?;

    // Without the submodule's own `.git`, Git would find and describe an
    // outer repository.
    let toplevel = git(&sac2c, &["rev-parse", "--show-toplevel"]).ok();
    let own = fs::canonicalize(&sac2c).ok();
    let is_own = matches!((toplevel, own), (Some(top), Some(own)) if Path::new(&top) == own);
    if !is_own {
        return Err(format!(
            "{} is not a Git repository of its own, so the version of sac2c cannot be described\n  Is the submodule checked out? Run `git submodule update --init`.",
            sac2c.display()
        ));
    }
    let version = git(&sac2c, &["describe", "--tags"])?;
    let release = table::release_of(&version)?;
    // The version changes with the commit of the submodule.
    let git_dir = git(&sac2c, &["rev-parse", "--absolute-git-dir"])?;
    println!("cargo::rerun-if-changed={git_dir}/HEAD");

    let table_file = out.join("sac2c_options.rs");
    fs::write(
        &table_file,
        table::write_table(&version, &release, &options, &classes),
    )
    .map_err(|error| format!("cannot write {}: {error}", table_file.display()))?;
    // For `knapsac --version`, whose text must be known when it is compiled.
    println!("cargo::rustc-env=KNAPSAC_SAC2C_RELEASE={release}");
    Ok(())
}

/// Runs the C preprocessor on `file`, with or without `DBUG_OFF`.
fn expand(file: &Path, includes: &[PathBuf], dbug_off: bool) -> Result<String, String> {
    let mut build = cc::Build::new();
    build.file(file).includes(includes).cargo_warnings(false);
    if dbug_off {
        build.define("DBUG_OFF", None);
    }
    let output = build
        .try_expand()
        .map_err(|error| format!("the C preprocessor failed on {FUNCTION}: {error}"))?;
    String::from_utf8(output)
        .map_err(|_| format!("the C preprocessor's output of {FUNCTION} is not UTF-8"))
}

/// Runs `git` in the submodule, and returns its output without the newline.
fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let command = format!("git {}", args.join(" "));
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .output()
        .map_err(|error| format!("cannot run `{command}` in {}: {error}", dir.display()))?;
    if !output.status.success() {
        return Err(format!(
            "`{command}` in {} failed ({}): {}",
            dir.display(),
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout)
        .map(|text| text.trim().to_string())
        .map_err(|_| format!("the output of `{command}` is not UTF-8"))
}
