//! Listing and removing the entries of the cache, for `knapsac cache list`
//! and `knapsac cache clean` (see "Removing entries" in
//! `doc/design/central-cache.md`).
//!
//! [`Cache::open_existing`] and [`Cache::open_for_removal`] open a cache
//! without creating it. [`Cache::entries`] lists its entries with their last
//! use, and [`Cache::remove`] removes entries while the exclusive lock on
//! `cache.lock` is held.

use std::ffi::OsString;
use std::fs::Metadata;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{
    Cache, CacheError, EntryKind, Mode, RootKind, check_location, create_parent, lock,
    metadata_if_exists, remove, root_kind, with_suffix,
};
use crate::file_access::{self, FileAccessError};
use crate::output::Output;

/// An entry of the cache, as `knapsac cache list` shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The kind of the entry.
    pub kind: EntryKind,
    /// The path relative to the cache, such as `src/<repo-key>/<commit>`, or
    /// `index`.
    pub path: PathBuf,
    /// The latest recorded use: for a source entry its `.used`, for a build
    /// entry the latest of its `.compiled`, its `.ran` and the last access
    /// of its module libraries, and for a script entry the latest of its
    /// `.compiled`, its `.ran` and the last access of its shared libraries.
    /// `None` for the kinds that record no use.
    pub last_use: Option<SystemTime>,
    /// The size of its files in bytes, without directories.
    pub size: u64,
}

impl Listed {
    /// Whether the entry's last use is more than `days` days before `now`,
    /// counted in whole days as [`day`] gives them, so as `knapsac cache list`
    /// shows them. An entry that records no use never is.
    pub fn unused_for(&self, days: u64, now: SystemTime) -> bool {
        match self.last_use {
            Some(last_use) => i128::from(day(now)) - i128::from(day(last_use)) > i128::from(days),
            None => false,
        }
    }
}

/// The day of a time: the number of days since 1970-01-01 in UTC, negative
/// before it.
///
/// ```
/// use std::time::{Duration, UNIX_EPOCH};
/// use knapsac::cache::manage::day;
///
/// assert_eq!(day(UNIX_EPOCH), 0);
/// assert_eq!(day(UNIX_EPOCH + Duration::from_secs(86_399)), 0);
/// assert_eq!(day(UNIX_EPOCH + Duration::from_secs(86_400)), 1);
/// assert_eq!(day(UNIX_EPOCH - Duration::from_secs(1)), -1);
/// ```
pub fn day(time: SystemTime) -> i64 {
    const SECONDS: u64 = 86_400;
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => (after.as_secs() / SECONDS) as i64,
        Err(before) => -(before.duration().as_secs().div_ceil(SECONDS) as i64),
    }
}

/// The year, month and day of the month of a [day]: the number of days
/// since 1970-01-01, negative before it.
///
/// ```
/// use knapsac::cache::manage::civil_date;
///
/// assert_eq!(civil_date(0), (1970, 1, 1));
/// assert_eq!(civil_date(11_016), (2000, 2, 29));
/// assert_eq!(civil_date(-1), (1969, 12, 31));
/// ```
pub fn civil_date(day: i64) -> (i64, i64, i64) {
    // After Howard Hinnant's `civil_from_days`.
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day_of_month = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day_of_month)
}

impl Cache {
    /// Opens the cache at `root` with the shared lock on `cache.lock`, as
    /// [`Cache::open`], but only if it exists: `None` if it does not, and it
    /// is not created. `knapsac cache list` uses it.
    ///
    /// Only a directory with `version` is a cache, and its `version` must be
    /// [`super::FORMAT`]. A missing location, and a directory that may become
    /// a cache, give `None` without a lock, and nothing is created in them.
    /// Any other directory is [`CacheError::NotACache`] (see "Only a cache is
    /// used" in `doc/design/central-cache.md`).
    pub fn open_existing(root: &Path, output: &Output) -> Result<Option<Cache>, CacheError> {
        Self::open_without_creating(root, Mode::Shared, "removes entries from the cache", output)
    }

    /// Opens the cache at `root` with the exclusive lock on `cache.lock`, so
    /// that [`Cache::remove`] can remove entries: `None` if it does not
    /// exist, and it is not created, as for [`Cache::open_existing`]. This
    /// waits until no other process holds the shared lock, and says so once.
    pub fn open_for_removal(root: &Path, output: &Output) -> Result<Option<Cache>, CacheError> {
        Self::open_without_creating(root, Mode::Exclusive, "uses the cache", output)
    }

    fn open_without_creating(
        root: &Path,
        mode: Mode,
        activity: &str,
        output: &Output,
    ) -> Result<Option<Cache>, CacheError> {
        check_location(root)?;
        match root_kind(root)? {
            RootKind::Cache => {}
            RootKind::MayBecomeCache => return Ok(None),
            RootKind::Other => {
                return Err(CacheError::NotACache {
                    path: root.to_path_buf(),
                });
            }
        }
        let lock = lock(&root.join("cache.lock"), mode, activity, output)?;
        let cache = Cache {
            root: root.to_path_buf(),
            mode,
            _lock: lock,
        };
        cache.check_version()?;
        Ok(Some(cache))
    }

    /// The entries of the cache, in the order of `knapsac cache list`: the
    /// source, build and script entries first, oldest first by their
    /// recorded use, and then manifest entries,
    /// scan entries and the copy of the index. Entries with the same order
    /// are sorted by path.
    ///
    /// Symbolic links are not followed, and files and directories that are
    /// not entries or the files that record their use are left out.
    pub fn entries(&self) -> Result<Vec<Listed>, CacheError> {
        let mut entries = self.walk()?.entries;
        entries.sort_by(|a, b| {
            let key = |entry: &Listed| {
                (
                    entry.last_use.is_none(),
                    entry.last_use,
                    entry.kind,
                    entry.path.clone(),
                )
            };
            key(a).cmp(&key(b))
        });
        Ok(entries)
    }

    /// Removes `entries`, as `knapsac cache clean` does:
    ///
    /// 1. Everything in `tmp/` is removed.
    /// 2. Each entry is renamed into `tmp/`, the files that record its use
    ///    are removed, and then the entry in `tmp/`. A source entry is
    ///    read-only, so its directory gets write permission back before the
    ///    rename, and every directory in it before it is deleted.
    /// 3. Files that record the use of an entry that does not exist are
    ///    removed, which an interrupted removal leaves.
    /// 4. `tmp/` and everything in `locks/` are removed, and so are the
    ///    directories above the entries that are empty now:
    ///    `src/<repo-key>/`, `manifest/<repo-key>/`,
    ///    `scan/<package-key>/<commit>/`, `scan/<package-key>/`,
    ///    `build/<package-key>/<module>/`, `build/<package-key>/`,
    ///    `script/<package-key>/<commit>/`, `script/<package-key>/`, and
    ///    `src/`, `manifest/`, `scan/`, `build/` and `script/`. An empty
    ///    directory inside an entry, such as that of a submodule, stays.
    ///
    /// `cache.lock`, `version` and the directory `locks/` stay.
    ///
    /// # Panics
    ///
    /// If the cache was not opened with [`Cache::open_for_removal`]: only the
    /// exclusive lock on `cache.lock` makes sure that no other process uses
    /// the entries and the locks.
    pub fn remove(&self, entries: &[Listed]) -> Result<(), CacheError> {
        assert_eq!(
            self.mode,
            Mode::Exclusive,
            "entries are only removed under the exclusive lock"
        );
        let tmp = self.root.join("tmp");
        remove(&tmp)?;
        for entry in entries {
            let path = self.root.join(&entry.path);
            let in_tmp = tmp.join(&entry.path);
            create_parent(&in_tmp)?;
            if entry.kind == EntryKind::Source {
                // A source entry is read-only, and on Linux moving a
                // directory needs write permission on it.
                file_access::add_owner_write_permission(&path)?;
            }
            file_access::rename(&path, &in_tmp)?;
            for use_kind in entry.kind.uses() {
                remove(&self.root.join(with_suffix(&entry.path, use_kind.suffix())))?;
            }
            remove(&in_tmp)?;
        }
        for orphan in self.walk()?.orphans {
            remove(&orphan)?;
        }
        remove(&tmp)?;
        for lock_file in children(&self.root.join("locks"))? {
            remove(&lock_file.0)?;
        }
        // `src/<repo-key>/`, `manifest/<repo-key>/`,
        // `scan/<package-key>/<commit>/`, `build/<package-key>/<module>/` and
        // `script/<package-key>/<commit>/`.
        for (kind, levels) in [
            ("src", 1),
            ("manifest", 1),
            ("scan", 2),
            ("build", 2),
            ("script", 2),
        ] {
            remove_empty_dirs(&self.root.join(kind), levels)?;
        }
        Ok(())
    }

    /// Finds the entries, and the files that record the use of an entry
    /// that does not exist.
    fn walk(&self) -> Result<Walk, CacheError> {
        let mut walk = Walk::default();
        for (repo, _) in dirs(&self.root.join("src"))? {
            self.add_level(&mut walk, EntryKind::Source, &repo)?;
        }
        for (repo, _) in dirs(&self.root.join("manifest"))? {
            self.add_level(&mut walk, EntryKind::Manifest, &repo)?;
        }
        for (package, _) in dirs(&self.root.join("scan"))? {
            for (commit, _) in dirs(&package)? {
                for (path, metadata) in children(&commit)? {
                    if metadata.is_file() {
                        walk.entries
                            .push(self.listed(EntryKind::Scan, &path, &metadata)?);
                    }
                }
            }
        }
        for (package, _) in dirs(&self.root.join("build"))? {
            for (module, _) in dirs(&package)? {
                self.add_level(&mut walk, EntryKind::Build, &module)?;
            }
        }
        for (package, _) in dirs(&self.root.join("script"))? {
            for (commit, _) in dirs(&package)? {
                self.add_level(&mut walk, EntryKind::Script, &commit)?;
            }
        }
        let index = self.root.join("index");
        if let Some(metadata) = metadata_if_exists(&index)?
            && metadata.is_dir()
        {
            walk.entries
                .push(self.listed(EntryKind::Index, &index, &metadata)?);
        }
        Ok(walk)
    }

    /// Adds the entries of `kind` in `parent`, which are directories, and
    /// the files next to them that record the use of an entry that does not
    /// exist.
    fn add_level(&self, walk: &mut Walk, kind: EntryKind, parent: &Path) -> Result<(), CacheError> {
        for (path, metadata) in children(parent)? {
            if metadata.is_dir() {
                walk.entries.push(self.listed(kind, &path, &metadata)?);
            } else if let Some(entry) = entry_of_use_file(kind, &path)
                && metadata_if_exists(&entry)?.is_none_or(|entry| !entry.is_dir())
            {
                walk.orphans.push(path);
            }
        }
        Ok(())
    }

    /// An entry with its last use and its size.
    fn listed(
        &self,
        kind: EntryKind,
        path: &Path,
        metadata: &Metadata,
    ) -> Result<Listed, CacheError> {
        let last_use = if kind.uses().is_empty() {
            None
        } else {
            Some(self.last_use(kind, path, metadata)?)
        };
        Ok(Listed {
            kind,
            path: path
                .strip_prefix(&self.root)
                .expect("the entries are inside the cache")
                .to_path_buf(),
            last_use,
            size: size(path, metadata)?,
        })
    }

    /// The latest recorded use of a source, build or script entry. If no
    /// file records it, which only happens if they were removed by hand, it
    /// is the time of change of the entry itself.
    fn last_use(
        &self,
        kind: EntryKind,
        path: &Path,
        metadata: &Metadata,
    ) -> Result<SystemTime, CacheError> {
        let mut times = Vec::new();
        for use_kind in kind.uses() {
            let use_file = with_suffix(path, use_kind.suffix());
            if let Some(metadata) = metadata_if_exists(&use_file)? {
                times.push(modified(&use_file, &metadata)?);
            }
        }
        if kind == EntryKind::Build {
            let module = path
                .parent()
                .and_then(Path::file_name)
                .expect("a build entry is inside the directory of its module");
            let mut prefix = OsString::from("lib");
            prefix.push(module);
            prefix.push("Mod");
            library_accesses(path, prefix.as_encoded_bytes(), &mut times)?;
        }
        if kind == EntryKind::Script {
            shared_library_accesses(path, &mut times)?;
        }
        match times.into_iter().max() {
            Some(time) => Ok(time),
            None => modified(path, metadata),
        }
    }
}

/// What [`Cache::walk`] finds.
#[derive(Default)]
struct Walk {
    entries: Vec<Listed>,
    orphans: Vec<PathBuf>,
}

/// The entry that a file records the use of, if its name has the suffix of
/// a use of `kind`.
fn entry_of_use_file(kind: EntryKind, path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    kind.uses()
        .iter()
        .find_map(|use_kind| name.strip_suffix(use_kind.suffix()))
        .filter(|entry| !entry.is_empty())
        .map(|entry| path.with_file_name(entry))
}

/// The times of last access of the module libraries in a build entry: the
/// files at any depth whose names start with `lib<module>Mod`.
fn library_accesses(
    dir: &Path,
    prefix: &[u8],
    times: &mut Vec<SystemTime>,
) -> Result<(), CacheError> {
    for (path, metadata) in children(dir)? {
        if metadata.is_dir() {
            library_accesses(&path, prefix, times)?;
        } else if metadata.is_file()
            && path
                .file_name()
                .is_some_and(|name| name.as_encoded_bytes().starts_with(prefix))
        {
            times.push(
                metadata
                    .accessed()
                    .map_err(io_error("read the time of last access of", &path))?,
            );
        }
    }
    Ok(())
}

/// The times of last access of the shared libraries in a script entry: the
/// regular files named `lib*.so*` or `lib*.dylib` directly in it, or that a
/// symbolic link with such a name directly in it points to, because the
/// system's loader reads the file that the link points to.
fn shared_library_accesses(dir: &Path, times: &mut Vec<SystemTime>) -> Result<(), CacheError> {
    for (path, metadata) in children(dir)? {
        let is_library = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| {
                name.strip_prefix("lib")
                    .is_some_and(|rest| rest.contains(".so") || rest.ends_with(".dylib"))
            });
        if !is_library {
            continue;
        }
        let metadata = if metadata.is_symlink() {
            // A link that points to nothing is not a library.
            match file_access::metadata(&path) {
                Ok(target) => target,
                Err(FileAccessError::Io { source, .. })
                    if source.kind() == io::ErrorKind::NotFound =>
                {
                    continue;
                }
                Err(error) => return Err(error.into()),
            }
        } else {
            metadata
        };
        if metadata.is_file() {
            times.push(
                metadata
                    .accessed()
                    .map_err(io_error("read the time of last access of", &path))?,
            );
        }
    }
    Ok(())
}

/// The size of the files in a file or directory, without following symbolic
/// links.
fn size(path: &Path, metadata: &Metadata) -> Result<u64, CacheError> {
    if metadata.is_dir() {
        let mut total = 0;
        for (child, metadata) in children(path)? {
            total += size(&child, &metadata)?;
        }
        Ok(total)
    } else {
        Ok(metadata.len())
    }
}

/// Removes the empty directories above the entries in `dir`, and `dir`
/// itself if it is empty then, without following symbolic links. `levels`
/// is the number of levels of directories between `dir` and its entries,
/// such as 1 for `src/<repo-key>/`. Nothing inside an entry is removed.
fn remove_empty_dirs(dir: &Path, levels: usize) -> Result<(), CacheError> {
    if levels > 0 {
        for (child, _) in dirs(dir)? {
            remove_empty_dirs(&child, levels - 1)?;
        }
    }
    if metadata_if_exists(dir)?.is_some_and(|metadata| metadata.is_dir())
        && children(dir)?.is_empty()
    {
        file_access::remove_dir(dir)?;
    }
    Ok(())
}

/// The paths in a directory with their metadata, without following symbolic
/// links, sorted. Nothing if the directory does not exist.
fn children(dir: &Path) -> Result<Vec<(PathBuf, Metadata)>, CacheError> {
    match metadata_if_exists(dir)? {
        Some(metadata) if metadata.is_dir() => {}
        _ => return Ok(Vec::new()),
    }
    let mut result = Vec::new();
    for path in file_access::read_dir(dir)? {
        // A path that is gone since the directory was read is left out.
        if let Some(metadata) = metadata_if_exists(&path)? {
            result.push((path, metadata));
        }
    }
    Ok(result)
}

/// The directories in a directory, as [`children`].
fn dirs(dir: &Path) -> Result<Vec<(PathBuf, Metadata)>, CacheError> {
    Ok(children(dir)?
        .into_iter()
        .filter(|(_, metadata)| metadata.is_dir())
        .collect())
}

fn modified(path: &Path, metadata: &Metadata) -> Result<SystemTime, CacheError> {
    metadata
        .modified()
        .map_err(io_error("read the time of change of", path))
}

fn io_error(operation: &'static str, path: &Path) -> impl FnOnce(io::Error) -> CacheError {
    let path = path.to_path_buf();
    move |source| {
        FileAccessError::Io {
            operation,
            path,
            source,
        }
        .into()
    }
}
