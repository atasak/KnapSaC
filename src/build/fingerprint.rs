//! The fingerprints of the modules and executables that are built in
//! `target/` (see "Fingerprints: what changed in `target/`" in
//! `doc/design/building-and-running.md`).
//!
//! A fingerprint is the SHA-256 of the build identity, of the contents of the
//! unit's file, of the other files of its package, and of the fingerprints or
//! build keys of the modules that it uses directly. KnapSaC compares
//! contents, not times of change.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::compile::Location;
use super::graph::{GraphInputs, ModuleGraph, ModuleId, Unit, Used, unit_file};
use super::{BuildError, hex, write_number, write_text};
use crate::file_access;
use crate::manifest::identifiers::PackageName;
use crate::manifest::lock_file::{FILE_NAME, TEMPORARY_FILE_NAME};
use crate::resolution::modules::BuildPackage;

/// The fingerprint of a module or executable in `target/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint {
    /// The fingerprint, in hexadecimal.
    pub value: String,
    /// The SHA-256 of the contents of the unit's file, in hexadecimal, as
    /// the file of the fingerprint holds it.
    pub source: String,
}

/// The names in the top directory of a package that are not among its other
/// files.
const LEFT_OUT: [&str; 5] = [
    "target",
    ".git",
    "KnapSaC.toml",
    FILE_NAME,
    TEMPORARY_FILE_NAME,
];

/// The SHA-256 of the other files of `package`: every file in its directory
/// except `target/`, `.git/`, `KnapSaC.toml`, `KnapSaC.lock` and
/// `.KnapSaC.lock.tmp` at the top, the files of its modules and executables,
/// and subdirectories that have their own `KnapSaC.toml`. Each file counts
/// with its path and its contents. A symbolic link is not followed: it
/// counts with its path and the path that it points to. Files that are
/// neither regular files, directories nor links, such as FIFOs, are left out.
pub fn other_files(package: &BuildPackage) -> Result<[u8; 32], BuildError> {
    let mut units: Vec<PathBuf> = package
        .modules
        .values()
        .map(|file| PathBuf::from(file.as_str()))
        .collect();
    units.extend(
        package
            .package
            .executables
            .iter()
            .map(|executable| PathBuf::from(executable.main.as_str())),
    );
    let mut inputs = Vec::new();
    add_dir(&package.dir, Path::new(""), &units, &mut inputs)?;
    Ok(Sha256::digest(&inputs).into())
}

/// Adds the other files in `dir`, which is `relative` in the package, to
/// `inputs`, in the order of their paths.
fn add_dir(
    dir: &Path,
    relative: &Path,
    units: &[PathBuf],
    inputs: &mut Vec<u8>,
) -> Result<(), BuildError> {
    for path in file_access::read_dir(&dir.join(relative))? {
        let name = path
            .file_name()
            .expect("an entry of a directory has a name");
        let relative = relative.join(name);
        if relative.parent() == Some(Path::new(""))
            && LEFT_OUT.iter().any(|left_out| name == *left_out)
        {
            continue;
        }
        let file_type = file_access::symlink_metadata(&path)?.file_type();
        let bytes = relative.as_os_str().as_encoded_bytes();
        if file_type.is_symlink() {
            inputs.push(b'l');
            write_text(inputs, bytes);
            let target = file_access::read_link(&path)?;
            write_text(inputs, target.as_os_str().as_encoded_bytes());
        } else if file_type.is_dir() {
            if !file_access::exists(&path.join("KnapSaC.toml"))? {
                add_dir(dir, &relative, units, inputs)?;
            }
        } else if file_type.is_file() && !units.contains(&relative) {
            inputs.push(b'f');
            write_text(inputs, bytes);
            inputs.extend_from_slice(&Sha256::digest(file_access::read(&path)?));
        }
    }
    Ok(())
}

/// The fingerprint of every unit of `graph` that is built in `target/`, as
/// `locations` says, each from those of the modules that it uses. `other`
/// keeps the SHA-256 of the [other files](other_files) of each package, so
/// that each package is read once per command.
pub fn fingerprints(
    inputs: &GraphInputs<'_>,
    graph: &ModuleGraph,
    locations: &BTreeMap<ModuleId, Location>,
    other: &mut BTreeMap<PackageName, [u8; 32]>,
) -> Result<BTreeMap<Unit, Fingerprint>, BuildError> {
    let mut found: BTreeMap<Unit, Fingerprint> = BTreeMap::new();
    let identity = inputs.identity.inputs();
    let mut units: Vec<Unit> = super::compile::dependencies_first(graph)
        .into_iter()
        .filter(|id| locations.get(id) == Some(&Location::Target))
        .map(Unit::Module)
        .collect();
    units.extend(graph.executables.keys().cloned().map(Unit::Executable));
    for unit in units {
        let (package, file) = unit_file(inputs, &unit);
        let package_name = match &unit {
            Unit::Module(id) => &id.package,
            Unit::Executable(_) => &inputs.project.name,
        };
        let others = match other.get(package_name) {
            Some(hash) => *hash,
            None => {
                let hash = other_files(package)?;
                other.insert(package_name.clone(), hash);
                hash
            }
        };
        let source = hex(&Sha256::digest(file_access::read(
            &package.dir.join(file.as_str()),
        )?));
        let used = match &unit {
            Unit::Module(id) => graph.modules.get(id),
            Unit::Executable(name) => graph.executables.get(name),
        };
        let mut bytes = Vec::new();
        write_text(&mut bytes, &identity);
        write_text(&mut bytes, source.as_bytes());
        bytes.extend_from_slice(&others);
        let modules: Vec<&ModuleId> = used
            .into_iter()
            .flatten()
            .filter_map(|used| match used {
                Used::Module(id) => Some(id),
                Used::Found(_) => None,
            })
            .collect();
        write_number(&mut bytes, modules.len() as u64);
        for id in modules {
            let key = match &locations[id] {
                Location::Cache(build) => build.key.as_str().to_string(),
                Location::Target => found[&Unit::Module(id.clone())].value.clone(),
            };
            write_text(&mut bytes, id.package.as_str().as_bytes());
            write_text(&mut bytes, id.module.as_str().as_bytes());
            write_text(&mut bytes, key.as_bytes());
        }
        let value = hex(&Sha256::digest(&bytes));
        found.insert(unit, Fingerprint { value, source });
    }
    Ok(found)
}
