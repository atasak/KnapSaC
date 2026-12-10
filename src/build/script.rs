//! Build scripts (see "Build scripts" in
//! `doc/design/building-and-running.md`).
//!
//! [`script_command`] gives the command line that runs a script,
//! and [`check_output`] checks what it made. The build runs the script of
//! the project or of a path dependency with its output directory
//! `target/<target>/<profile>/script/<package>/` and its fingerprint, and
//! that of a package from the index or from Git in its
//! [script entry](script_entry) in the cache.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

use super::fingerprint::other_files;
use super::graph::GraphInputs;
use super::{BuildError, hex, toml_string, write_text};
use crate::cache::keys::PackageKey;
use crate::cache::{Cache, Entry, Use};
use crate::file_access;
use crate::manifest::configuration::PackagePath;
use crate::manifest::identifiers::{Commit, PackageName};
use crate::manifest::lock_file::PackageKind;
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
/// `out` and point to something, not to a loop of links. Anything else is
/// [`BuildError::ScriptOutput`], with the path in the output.
pub fn check_output(
    out: &Path,
    package: &PackageName,
    build: &PackagePath,
) -> Result<(), BuildError> {
    let real_out = file_access::canonicalize(out)?;
    check_dir(out, Path::new(""), &real_out, package, build)
}

/// The problem of a symbolic link in a script's output that points to
/// nothing, also through a loop of links.
const NOTHING: &str = "a symbolic link that points to nothing";

/// The problem of a symbolic link in a script's output that leaves it.
const LEAVES: &str = "a symbolic link that leaves its output";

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
        let problem = match file_access::symlink_metadata(&path) {
            // A link in a loop, which the check of the path cannot follow,
            // so without `real-directories` its target cannot be read either.
            Err(error) if file_access::is_link_loop(&error) => {
                let shown = match file_access::read_link(&path) {
                    Ok(target) => format!("{} -> {}", relative.display(), target.display()),
                    Err(_) => relative.display().to_string(),
                };
                Some((NOTHING, shown))
            }
            Err(error) => return Err(error.into()),
            Ok(metadata) => check_entry(
                out,
                &path,
                &relative,
                metadata.file_type(),
                real_out,
                package,
                build,
            )?,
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

/// Checks `path`, `relative` in the output directory `out`, whose type is
/// `file_type`, as [`check_dir`] does, and returns its problem and how it is
/// shown, if it has one.
fn check_entry(
    out: &Path,
    path: &Path,
    relative: &Path,
    file_type: std::fs::FileType,
    real_out: &Path,
    package: &PackageName,
    build: &PackagePath,
) -> Result<Option<(&'static str, String)>, BuildError> {
    let problem = if file_type.is_symlink() {
        let target = file_access::read_link(path)?;
        let shown = format!("{} -> {}", relative.display(), target.display());
        if target.is_absolute() || leaves(relative, &target) {
            Some((LEAVES, shown))
        } else {
            match file_access::exists(path) {
                Ok(true) if !file_access::canonicalize(path)?.starts_with(real_out) => {
                    Some((LEAVES, shown))
                }
                Ok(true) => None,
                Ok(false) => Some((NOTHING, shown)),
                Err(error) if file_access::is_link_loop(&error) => Some((NOTHING, shown)),
                Err(error) => return Err(error.into()),
            }
        }
    } else if file_type.is_dir() {
        check_dir(out, relative, real_out, package, build)?;
        None
    } else if file_type.is_file() {
        None
    } else {
        Some((
            "a file that is not a regular file, a directory or a symbolic link",
            relative.display().to_string(),
        ))
    };
    Ok(problem)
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

/// The script entry of the package `name` of a build with the inputs
/// `inputs`, `script/<package-key>/<commit>/<identity>`, if the package
/// comes from the index or from Git and has a build script; `None` for
/// another package.
pub fn script_entry(inputs: &GraphInputs<'_>, name: &PackageName) -> Option<Entry> {
    inputs.packages.get(name)?.package.build.as_ref()?;
    match &inputs.lock.packages.get(name)?.kind {
        PackageKind::Repository(repository) => Some(Entry::script(
            &PackageKey::new(name, &repository.git),
            &repository.commit,
            &inputs.identity.hash(),
        )),
        PackageKind::Project | PackageKind::RelativePath(_) | PackageKind::AbsolutePath(_) => None,
    }
}

/// The output directory of the build script of each package of a build with
/// the inputs `inputs` that has one: its [script entry](script_entry) in
/// `cache` for a package from the index or from Git, and otherwise
/// `target/<target>/<profile>/script/<package>/`.
pub fn script_outputs(inputs: &GraphInputs<'_>, cache: &Cache) -> BTreeMap<PackageName, PathBuf> {
    inputs
        .packages
        .iter()
        .filter(|(_, package)| package.package.build.is_some())
        .map(|(name, _)| {
            let out = match script_entry(inputs, name) {
                Some(entry) => cache.entry_path(&entry),
                None => script_dir(inputs.build_dir, name),
            };
            (name.clone(), out)
        })
        .collect()
}

/// A build script of one build.
pub(super) struct Script<'a> {
    /// Its package.
    pub package: &'a BuildPackage,
    /// Its `build`.
    pub build: &'a PackagePath,
    /// The target of the build.
    pub target: &'a Target,
    /// The command that compiles C for the build, `<sac2c> -t <target>
    /// <options>`.
    pub compile_c: Vec<OsString>,
}

/// A build script that [`run_in_target`] runs.
pub(super) struct TargetScript<'a> {
    /// The script.
    pub script: Script<'a>,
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
    target_script: &TargetScript<'_>,
    work_dir: &Path,
    title: &str,
    output: &Output,
) -> Result<(), BuildError> {
    let script = &target_script.script;
    let package = script.package;
    let name = &package.package.name;
    output.status("Building", title);
    let fingerprint_file = script_fingerprint_path(target_script.build_dir, name);
    if file_access::symlink_metadata(&fingerprint_file).is_ok() {
        file_access::remove_file(&fingerprint_file)?;
    }
    let out = script_dir(target_script.build_dir, name);
    new_script_dir(&out)?;
    let run_dir = match &package.package.build_in {
        Some(dir) => package.dir.join(dir.as_str()),
        None => {
            new_script_dir(work_dir)?;
            work_dir.to_path_buf()
        }
    };
    let result = run(script, &out, &run_dir, true, output);
    if package.package.build_in.is_none() {
        let removed = remove_script_dir(work_dir);
        result?;
        removed?;
    } else {
        result?;
    }
    check_output(&out, name, script.build)?;
    if other_files(package)? != target_script.others {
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
        format!(
            "fingerprint = {}\n",
            toml_string(&target_script.fingerprint)
        ),
    )?;
    Ok(())
}

/// Makes the empty directory `dir` for a build script in `target/`, its
/// working or output directory, and first [removes](remove_script_dir) what
/// is there.
fn new_script_dir(dir: &Path) -> Result<(), BuildError> {
    if file_access::symlink_metadata(dir).is_ok() {
        remove_script_dir(dir)?;
    }
    new_work_dir(dir)?;
    Ok(())
}

/// Removes the directory `dir` of a build script in `target/` with what is
/// in it. The owner first gets write permission on each directory in it,
/// because the script may have left one without it.
fn remove_script_dir(dir: &Path) -> Result<(), BuildError> {
    file_access::add_owner_write_permission_to_dirs(dir)?;
    Ok(file_access::remove_dir_all(dir)?)
}

/// Makes the script entry `entry` of `script`, of a package from the index
/// or from Git at `commit`, if it does not exist yet, as in "Making an
/// entry" in `doc/design/central-cache.md`, and records its use in its
/// `.compiled`, also when it existed.
///
/// The script runs with `tmp/<entry>` as its output directory, in the new
/// empty directory `tmp/<entry>.cwd`, or in the package's `build-in` in its
/// read-only source entry. The `Building` line, with the rest `title`, is
/// printed only when it runs, and with `--verbose` the line `Running`. What
/// the script wrote is not printed, unless it fails. Its output is
/// [checked](check_output) before the entry is renamed. While another
/// process makes the entry, this prints once `Waiting for another KnapSaC
/// process that runs the build script of <package> <commit>…`, with the
/// first 8 digits of the commit, and waits.
pub(super) fn run_in_cache(
    script: &Script<'_>,
    entry: &Entry,
    commit: &Commit,
    cache: &Cache,
    title: &str,
    output: &Output,
) -> Result<(), BuildError> {
    let package = script.package;
    let name = &package.package.name;
    let activity = format!("runs the build script of {name} {}…", &commit.as_str()[..8]);
    cache.make_entry(entry, &activity, output, |tmp| {
        output.status("Building", title);
        file_access::create_dir_all(&tmp.entry)?;
        let run_dir = match &package.package.build_in {
            Some(dir) => package.dir.join(dir.as_str()),
            None => {
                file_access::create_dir_all(&tmp.cwd)?;
                tmp.cwd.clone()
            }
        };
        run(script, &tmp.entry, &run_dir, false, output)?;
        check_output(&tmp.entry, name, script.build)
    })?;
    cache.record_use(entry, Use::Compiled)?;
    Ok(())
}

/// Runs `script` in `dir` with the output directory `out`, and prints what
/// it wrote if `show`, as [`run_in_target`] describes.
fn run(
    script: &Script<'_>,
    out: &Path,
    dir: &Path,
    show: bool,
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
    if show && !said.is_empty() {
        output.block(&said);
    }
    Ok(())
}
