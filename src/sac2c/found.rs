//! How [`Sac2c::found_modules`] finds the modules that `sac2c` finds itself
//! (see "A module that `sac2c` finds itself" in
//! `doc/design/versions-and-lock-file.md`).

use std::env;
use std::io;
use std::path::{Path, PathBuf};

use super::{FoundModules, FoundTree, Sac2c, Sac2cError, Target, describe};
use crate::file_access::{FileAccessError, list_dir};
use crate::manifest::identifiers::ModuleName;
use crate::output::Output;

impl Sac2c {
    /// A setting that becomes part of a path: it must not contain `/` or be
    /// `..`, and may be empty only if `may_be_empty`.
    fn path_part(
        &self,
        target: &Target,
        name: &str,
        may_be_empty: bool,
        work_dir: &Path,
        messages: &Output,
    ) -> Result<String, Sac2cError> {
        let value = self.setting(target, name, work_dir, messages)?;
        if value.contains('/') || value == ".." || (value.is_empty() && !may_be_empty) {
            return Err(Sac2cError::Setting {
                command: describe(&["-t", target.as_str(), "-C", name]),
                value,
            });
        }
        Ok(value)
    }

    /// The modules that `sac2c` finds itself for `target`: the trees in the
    /// directories of `TREE_OUTPUTDIR`, `SAC_TREE_PATH` and `TREEPATH`, with
    /// and without the target's variant, and the compiler's own modules.
    /// Each call of `sac2c` runs in the empty directory `work_dir`, as with
    /// [`Sac2c::run`].
    ///
    /// `TREE_OUTPUTDIR`, `TREEPATH` and `SAC_TREE_PATH` are split on `:`, as
    /// `sac2c` adds them to its search path as text. Empty and relative
    /// entries are left out, because they find nothing in an empty
    /// directory, and so is a directory that does not exist. The directories
    /// are listed through [`list_dir`], which also reads outside the test
    /// directories.
    ///
    /// ```
    /// use knapsac::manifest::identifiers::ModuleName;
    /// use knapsac::sac2c::{FoundModule, Sac2c, Target};
    /// use knapsac::testing::{TestDir, no_output};
    ///
    /// let dir = TestDir::new();
    /// let trees = dir.dir("lib").join("tree/host/seq");
    /// knapsac::file_access::create_dir_all(&trees).unwrap();
    /// knapsac::file_access::write(&trees.join("libArrayTree.so"), "").unwrap();
    /// let lib = dir.join("lib");
    /// let sac2c = dir.sac2c(&[
    ///     ("TREE_OUTPUTDIR", lib.to_str().unwrap()),
    ///     ("TREEPATH", ""),
    ///     ("TARGET_ENV", "host"),
    ///     ("SBI", "seq"),
    ///     ("VARIANT", ""),
    ///     ("TREE_DLLEXT", ".so"),
    /// ]);
    /// let sac2c = Sac2c::new(sac2c, None);
    /// let target = Target::new("seq").unwrap();
    /// let found = sac2c
    ///     .found_modules(&target, &dir.join("work"), &no_output())
    ///     .unwrap();
    /// let array = ModuleName::new("array").unwrap();
    /// let Some(FoundModule::Tree(tree)) = found.find(&array) else { panic!() };
    /// assert_eq!(tree.path, trees.join("libArrayTree.so"));
    /// ```
    pub fn found_modules(
        &self,
        target: &Target,
        work_dir: &Path,
        messages: &Output,
    ) -> Result<FoundModules, Sac2cError> {
        let output_dir = self.setting(target, "TREE_OUTPUTDIR", work_dir, messages)?;
        let tree_path = self.setting(target, "TREEPATH", work_dir, messages)?;
        let target_env = self.path_part(target, "TARGET_ENV", false, work_dir, messages)?;
        let sbi = self.path_part(target, "SBI", false, work_dir, messages)?;
        let variant = self.path_part(target, "VARIANT", true, work_dir, messages)?;
        let extension = self.path_part(target, "TREE_DLLEXT", false, work_dir, messages)?;

        // The order in which `sac2c` searches (see "The search order" in
        // `doc/design/sac-compiler-integration.md`).
        let mut dirs: Vec<PathBuf> = env::split_paths(&output_dir).collect();
        if let Some(value) = &self.sac_tree_path {
            dirs.extend(env::split_paths(value));
        }
        dirs.extend(env::split_paths(&tree_path));
        let mut seen: Vec<PathBuf> = Vec::new();
        for dir in dirs {
            if dir.is_absolute() && !seen.contains(&dir) {
                seen.push(dir);
            }
        }

        let with_variant = format!("Tree{variant}{extension}");
        let without_variant = format!("Tree{extension}");
        let tree_dir = Path::new("tree").join(&target_env).join(&sbi);
        let mut trees = Vec::new();
        for dir in seen {
            let dir = dir.join(&tree_dir);
            let entries = match list_dir(&dir) {
                Ok(entries) => entries,
                Err(FileAccessError::Io { source, .. })
                    if matches!(
                        source.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                    ) =>
                {
                    continue;
                }
                Err(error) => return Err(error.into()),
            };
            for entry in entries {
                let Some(name) = entry.name.to_str() else {
                    continue;
                };
                let Some(rest) = name.strip_prefix("lib") else {
                    continue;
                };
                // Without a variant, both suffixes are the same, and the
                // first gives the tree.
                let parsed = [(&with_variant, true), (&without_variant, false)]
                    .into_iter()
                    .find_map(|(suffix, has_variant)| {
                        let module = ModuleName::new(rest.strip_suffix(suffix.as_str())?).ok()?;
                        Some((module, has_variant))
                    });
                if let Some((module, has_variant)) = parsed {
                    trees.push(FoundTree {
                        module,
                        path: dir.join(name),
                        has_variant,
                        size: entry.size,
                        modified: entry.modified,
                    });
                }
            }
        }
        Ok(FoundModules {
            trees,
            tree_suffix: with_variant,
            tree_dir,
        })
    }
}
