//! `knapsac cache list` and `knapsac cache clean` (see
//! `doc/design/command-line-interface.md`), which show and remove the
//! entries of the [central cache](crate::cache).
//!
//! Both return the text for standard output, which the program prints, and
//! print their messages through [`Output`].

use std::path::Path;
use std::time::SystemTime;

use crate::cache::manage::{Listed, day};
use crate::cache::{Cache, CacheError, EntryKind};
use crate::output::Output;

/// What `knapsac cache clean` removes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    /// `--unused-days <n>`: the source and build entries whose last use is
    /// more than `n` days ago.
    UnusedDays(u64),
    /// `--all`: every entry.
    All,
}

/// `knapsac cache list`: prints `Cache: <root>`, and returns one line per
/// entry with its last use, its size and its path, followed by the total.
/// With `unused_days`, only the entries that `knapsac cache clean
/// --unused-days` would remove are listed.
///
/// A cache that does not exist, also in a directory that may become a cache,
/// is listed as empty, and nothing is created. Any other directory without
/// `version` is [`CacheError::NotACache`] (see [`Cache::open_existing`]).
///
/// ```
/// use knapsac::commands::cache::list;
/// use knapsac::testing::{TestDir, no_output};
///
/// let dir = TestDir::new();
/// let root = dir.path().join("cache");
/// assert_eq!(list(&root, None, &no_output()).unwrap(), "Total: 0 entries, 0 B\n");
/// assert!(!root.exists());
/// ```
pub fn list(root: &Path, unused_days: Option<u64>, output: &Output) -> Result<String, CacheError> {
    let cache = Cache::open_existing(root, output)?;
    output.note(format!("Cache: {}", root.display()));
    let entries = match &cache {
        Some(cache) => cache.entries()?,
        None => Vec::new(),
    };
    let entries = match unused_days {
        Some(days) => select(entries, Selection::UnusedDays(days)),
        None => entries,
    };
    Ok(listing(&entries))
}

/// `knapsac cache clean`: removes the entries that `selection` chooses,
/// with the exclusive lock on `cache.lock`.
///
/// Before it removes anything, it warns if build entries will be removed.
/// It then removes the entries, everything in `tmp/` and the files in
/// `locks/`, and prints `Removed <n> entries, <size>`. With `dry_run`, it
/// prints `Cache: <root>` and the same warning, removes nothing, and returns
/// the entries in the form of [`list`]. Otherwise it returns nothing.
///
/// A cache that does not exist is not created, and nothing is removed, as
/// for [`list`].
pub fn clean(
    root: &Path,
    selection: Selection,
    dry_run: bool,
    output: &Output,
) -> Result<String, CacheError> {
    let cache = Cache::open_for_removal(root, output)?;
    let entries = match &cache {
        Some(cache) => select(cache.entries()?, selection),
        None => Vec::new(),
    };
    if dry_run {
        output.note(format!("Cache: {}", root.display()));
    }
    let builds = entries
        .iter()
        .filter(|entry| entry.kind == EntryKind::Build)
        .count();
    if builds > 0 {
        output.warning(
            format!(
                "removing {builds} {} of modules",
                if builds == 1 { "build" } else { "builds" }
            ),
            &[
                "Programs that were built earlier and use them do not start when run",
                "directly, until `knapsac build` or `knapsac run` builds them again.",
            ],
        );
    }
    if dry_run {
        return Ok(listing(&entries));
    }
    if let Some(cache) = &cache {
        cache.remove(&entries)?;
    }
    output.status("Removed", total(&entries));
    Ok(String::new())
}

/// The entries that `selection` chooses.
fn select(entries: Vec<Listed>, selection: Selection) -> Vec<Listed> {
    match selection {
        Selection::All => entries,
        Selection::UnusedDays(days) => {
            let now = SystemTime::now();
            entries
                .into_iter()
                .filter(|entry| entry.unused_for(days, now))
                .collect()
        }
    }
}

/// The lines of `knapsac cache list`, each with its end of line.
fn listing(entries: &[Listed]) -> String {
    let mut text = String::new();
    for entry in entries {
        let last_use = match entry.last_use {
            Some(time) => format_date(time),
            None => "-".to_string(),
        };
        text += &format!(
            "{last_use:>10} {:>9}  {}\n",
            format_size(entry.size),
            entry.path.display()
        );
    }
    text += &format!("Total: {}\n", total(entries));
    text
}

/// `<n> entries, <size>`.
fn total(entries: &[Listed]) -> String {
    let size = entries.iter().map(|entry| entry.size).sum();
    format!(
        "{} {}, {}",
        entries.len(),
        if entries.len() == 1 {
            "entry"
        } else {
            "entries"
        },
        format_size(size)
    )
}

/// A size in bytes as `knapsac cache list` shows it: in bytes below 1 KiB,
/// and otherwise with one decimal in the largest unit that keeps the number
/// at least 1.
///
/// ```
/// use knapsac::commands::cache::format_size;
///
/// assert_eq!(format_size(0), "0 B");
/// assert_eq!(format_size(1023), "1023 B");
/// assert_eq!(format_size(1024), "1.0 KiB");
/// assert_eq!(format_size(831_488), "812.0 KiB");
/// assert_eq!(format_size(9_751_757), "9.3 MiB");
/// assert_eq!(format_size(1_288_490_189), "1.2 GiB");
/// ```
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// The day of a time as `YYYY-MM-DD`, in UTC.
///
/// ```
/// use std::time::{Duration, UNIX_EPOCH};
/// use knapsac::commands::cache::format_date;
///
/// assert_eq!(format_date(UNIX_EPOCH), "1970-01-01");
/// assert_eq!(format_date(UNIX_EPOCH + Duration::from_secs(951_782_400)), "2000-02-29");
/// assert_eq!(format_date(UNIX_EPOCH + Duration::from_secs(1_796_342_399)), "2026-12-03");
/// ```
pub fn format_date(time: SystemTime) -> String {
    // The civil calendar from a day number, after Howard Hinnant's
    // `civil_from_days`.
    let z = day(time) + 719_468;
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
    format!("{year:04}-{month:02}-{day_of_month:02}")
}
