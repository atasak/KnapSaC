//! Build scripts (see "Build scripts" in
//! `doc/design/building-and-running.md`).
//!
//! [`script_command`] gives the command line that runs a script,
//! and [`check_output`] checks what it made. The build runs the script of
//! the project or of a path dependency with its output directory
//! `target/<target>/<profile>/script/<package>/` and its fingerprint.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

use super::fingerprint::other_files;
use super::{BuildError, hex, toml_string, write_text};
use crate::file_access;
use crate::manifest::configuration::PackagePath;
use crate::manifest::identifiers::PackageName;
use crate::output::{Output, Verbosity, shell_words};
use crate::resolution::modules::BuildPackage;
use crate::sac2c::{Target, new_work_dir, written};

/// The command line that runs the build script `script`, with `compile_c`,
/// the command that compiles C for the build, `<sac2c> -t <target>
/// <options>`, as its arguments. If the script's first line starts with
/// `#!`, the program that it names runs the script, with at most one
/// argument after it, as the system's kernel does: the program ends at the
/// first space or tab, and the rest of the line is one argument. Otherwise,
/// and for a `#!` without a program, `sh` runs it.
///
/// ```
/// use std::ffi::OsString;
/// use knapsac::build::script::script_command;
/// use knapsac::file_access;
/// use knapsac::testing::TestDir;
///
/// let dir = TestDir::new();
/// let script = dir.path().join("build.py");
/// file_access::write(&script, "#!/usr/bin/env python3\nprint()\n").unwrap();
/// let command = script_command(&script, &[OsString::from("sac2c")]).unwrap();
/// let expected = ["/usr/bin/env", "python3", script.to_str().unwrap(), "sac2c"];
/// assert_eq!(command, expected.map(OsString::from));
/// ```
pub fn script_command(script: &Path, compile_c: &[OsString]) -> Result<Vec<OsString>, BuildError> {
    let contents = file_access::read(script)?;
    let first_line = contents.split(|&byte| byte == b'\n').next().unwrap_or(&[]);
    let mut command = Vec::new();
    if let Some(rest) = first_line.strip_prefix(b"#!") {
        let rest = String::from_utf8_lossy(rest);
        let rest = rest.trim_start_matches([' ', '\t']);
        let (program, argument) = match rest.split_once([' ', '\t']) {
            Some((program, argument)) => (program, argument.trim_matches([' ', '\t'])),
            None => (rest, ""),
        };
        if !program.is_empty() {
            command.push(OsString::from(program));
            if !argument.is_empty() {
                command.push(OsString::from(argument));
            }
        }
    }
    if command.is_empty() {
        command.push(OsString::from("sh"));
    }
    command.push(script.as_os_str().to_os_string());
    command.extend(compile_c.iter().cloned());
    Ok(command)
}

/// The variables that a build script gets in its environment, in the order
/// of the design's table: its output directory `out`, the package's
/// directory, the package's name and the target.
pub fn script_variables(
    out: &Path,
    package_dir: &Path,
    package: &PackageName,
    target: &Target,
) -> Vec<(&'static str, OsString)> {
    vec![
        ("KNAPSAC_OUT_DIR", out.as_os_str().to_os_string()),
        (
            "KNAPSAC_PACKAGE_DIR",
            package_dir.as_os_str().to_os_string(),
        ),
        ("KNAPSAC_PACKAGE", OsString::from(package.as_str())),
        ("KNAPSAC_TARGET", OsString::from(target.as_str())),
    ]
}

/// Checks the output directory `out` of the build script `build` of
/// `package`, after it has run: it may hold only regular files,
/// directories, and symbolic links with a relative path that stay inside
/// `out` and point to something. Anything else is
/// [`BuildError::ScriptOutput`], with the path in the output.
pub fn check_output(
    out: &Path,
    package: &PackageName,
    build: &PackagePath,
) -> Result<(), BuildError> {
    let real_out = file_access::canonicalize(out)?;
    check_dir(out, Path::new(""), &real_out, package, build)
}

/// Checks the directory `relative` in the output directory `out`, whose
/// path without links is `real_out`, as [`check_output`] describes.
fn check_dir(
    out: &Path,
    relative: &Path,
    real_out: &Path,
    package: &PackageName,
    build: &PackagePath,
) -> Result<(), BuildError> {
    for path in file_access::read_dir(&out.join(relative))? {
        let relative = relative.join(
            path.file_name()
                .expect("an entry of a directory has a name"),
        );
        let file_type = file_access::symlink_metadata(&path)?.file_type();
        let problem = if file_type.is_symlink() {
            let target = file_access::read_link(&path)?;
            let shown = format!("{} -> {}", relative.display(), target.display());
            if target.is_absolute() || leaves(&relative, &target) {
                Some(("a symbolic link that leaves its output", shown))
            } else if !file_access::exists(&path)? {
                Some(("a symbolic link that points to nothing", shown))
            } else if !file_access::canonicalize(&path)?.starts_with(real_out) {
                Some(("a symbolic link that leaves its output", shown))
            } else {
                None
            }
        } else if file_type.is_dir() {
            check_dir(out, &relative, real_out, package, build)?;
            None
        } else if file_type.is_file() {
            None
        } else {
            Some((
                "a file that is not a regular file, a directory or a symbolic link",
                relative.display().to_string(),
            ))
        };
        if let Some((problem, shown)) = problem {
            return Err(BuildError::ScriptOutput {
                package: package.clone(),
                problem,
                details: vec![
                    shown,
                    format!(
                        "{build} must make only regular files, directories and links inside KNAPSAC_OUT_DIR."
                    ),
                ],
            });
        }
    }
    Ok(())
}

/// Whether the relative path `target` of the symbolic link `link`, a path
/// in the output, leaves the output, read without following other links.
fn leaves(link: &Path, target: &Path) -> bool {
    let mut depth = link.components().count() as i64 - 1;
    for component in target.components() {
        match component {
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return true;
                }
            }
            Component::Normal(_) => depth += 1,
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
        }
    }
    false
}

/// The output directory of the build script of `package` in the build's
/// directory `build_dir`: `script/<package>/`.
pub(super) fn script_dir(build_dir: &Path, package: &PackageName) -> PathBuf {
    build_dir.join("script").join(package.as_str())
}

/// The file of the fingerprint of the build script of `package` in the
/// build's directory `build_dir`: `fingerprints/script/<package>.toml`.
pub(super) fn script_fingerprint_path(build_dir: &Path, package: &PackageName) -> PathBuf {
    build_dir
        .join("fingerprints")
        .join("script")
        .join(format!("{package}.toml"))
}

/// The fingerprint of a build script in `target/`, in hexadecimal: the
/// SHA-256 of the build identity's `identity` inputs and of `others`, the
/// SHA-256 of the [other files](other_files) of its package, which include
/// the script.
pub(super) fn script_fingerprint(identity: &[u8], others: &[u8; 32]) -> String {
    let mut bytes = Vec::new();
    write_text(&mut bytes, identity);
    bytes.extend_from_slice(others);
    hex(&Sha256::digest(&bytes))
}

/// A build script that [`run_in_target`] runs.
pub(super) struct TargetScript<'a> {
    /// Its package.
    pub package: &'a BuildPackage,
    /// Its `build`.
    pub build: &'a PackagePath,
    /// The target of the build.
    pub target: &'a Target,
    /// The command that compiles C for the build, `<sac2c> -t <target>
    /// <options>`.
    pub compile_c: Vec<OsString>,
    /// The directory of the build, `target/<target>/<profile>/`.
    pub build_dir: &'a Path,
    /// Its fingerprint.
    pub fingerprint: String,
    /// The SHA-256 of the [other files](other_files) of its package before
    /// it runs.
    pub others: [u8; 32],
}

/// Runs the build script `script` of the project or a path dependency, in
/// the new empty directory `work_dir`, or in the package's `build-in`, with
/// its output directory `target/<target>/<profile>/script/<package>/`, which
/// is emptied first. Its fingerprint is removed before it runs, and written
/// after it succeeds. The script, its working directory, its output
/// directory and the package's directory are checked first. `title` is the
/// rest of the `Building` line, which is printed first; with `--verbose`,
/// the line `Running` follows with the variables and the command line.
///
/// What the script wrote is printed as one block after it ends. A script
/// that fails is [`BuildError::ScriptFailed`]; then its
/// [output](check_output) is checked, and the other files of its package
/// must not have changed, or the result is
/// [`BuildError::ScriptChangedPackage`].
pub(super) fn run_in_target(
    script: &TargetScript<'_>,
    work_dir: &Path,
    title: &str,
    output: &Output,
) -> Result<(), BuildError> {
    let package = script.package;
    let name = &package.package.name;
    output.status("Building", title);
    let fingerprint_file = script_fingerprint_path(script.build_dir, name);
    if file_access::symlink_metadata(&fingerprint_file).is_ok() {
        file_access::remove_file(&fingerprint_file)?;
    }
    let out = script_dir(script.build_dir, name);
    new_work_dir(&out)?;
    let run_dir = match &package.package.build_in {
        Some(dir) => package.dir.join(dir.as_str()),
        None => {
            new_work_dir(work_dir)?;
            work_dir.to_path_buf()
        }
    };
    let result = run(script, &out, &run_dir, output);
    if package.package.build_in.is_none() {
        let removed = file_access::remove_dir_all(work_dir);
        result?;
        removed?;
    } else {
        result?;
    }
    check_output(&out, name, script.build)?;
    if other_files(package)? != script.others {
        return Err(BuildError::ScriptChangedPackage {
            package: name.clone(),
            details: vec![format!(
                "{} must write only in KNAPSAC_OUT_DIR.",
                script.build
            )],
        });
    }
    if let Some(parent) = fingerprint_file.parent() {
        file_access::create_dir_all(parent)?;
    }
    file_access::write(
        &fingerprint_file,
        format!("fingerprint = {}\n", toml_string(&script.fingerprint)),
    )?;
    Ok(())
}

/// Runs `script` in `dir` with the output directory `out`, and prints what
/// it wrote, as [`run_in_target`] describes.
fn run(
    script: &TargetScript<'_>,
    out: &Path,
    dir: &Path,
    output: &Output,
) -> Result<(), BuildError> {
    let package = script.package;
    let name = &package.package.name;
    let script_path = package.dir.join(script.build.as_str());
    for path in [&script_path, dir, out, &package.dir] {
        file_access::check_path(path)?;
    }
    let command_line = script_command(&script_path, &script.compile_c)?;
    let variables = script_variables(out, &package.dir, name, script.target);
    let assignments: Vec<OsString> = variables
        .iter()
        .map(|(variable, value)| {
            let mut assignment = OsString::from(format!("{variable}="));
            assignment.push(value);
            assignment
        })
        .collect();
    if output.verbosity() == Verbosity::Verbose {
        output.status(
            "Running",
            shell_words(
                assignments
                    .iter()
                    .chain(&command_line)
                    .map(OsString::as_os_str),
            ),
        );
    }
    let described = shell_words(command_line.iter().map(OsString::as_os_str));
    let mut command = Command::new(&command_line[0]);
    command.args(&command_line[1..]).current_dir(dir);
    for (variable, value) in &variables {
        command.env(variable, value);
    }
    let result = command.output().map_err(|source| BuildError::ScriptStart {
        package: name.clone(),
        command: described.clone(),
        source,
    })?;
    let said = written(&result);
    if !result.status.success() {
        let mut details = vec![format!("Working directory: {}", dir.display())];
        details.extend(
            assignments
                .iter()
                .map(|assignment| assignment.to_string_lossy().into_owned()),
        );
        details.extend(said.lines().map(String::from));
        return Err(BuildError::ScriptFailed {
            package: name.clone(),
            command: described,
            status: result.status,
            details,
        });
    }
    if !said.is_empty() {
        output.block(&said);
    }
    Ok(())
}
