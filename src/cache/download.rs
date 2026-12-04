//! Downloading a version into a source entry (see "Downloading a version" in
//! `doc/design/central-cache.md`).

use std::path::PathBuf;

use super::keys::RepoKey;
use super::{Cache, CacheError, Entry, ExpectedTag, TmpPaths};
use crate::file_access;
use crate::git::Git;
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::{Commit, PackageName, RefName};
use crate::output::Output;

impl Cache {
    /// Makes the source entry `src/<repo-key>/<commit>` of the repository at
    /// `url` from the tag `tag`, which should point to `commit`, and returns
    /// its absolute path.
    ///
    /// If the entry exists, it is used without contacting the remote.
    /// Otherwise only the tag is fetched, with its commit and no history,
    /// into `tmp/<entry>.git`, and the commit's files are written into the
    /// entry, without `.git`. A tag that points to another commit is
    /// [`CacheError::MovedTag`], and a tag that does not exist
    /// [`CacheError::MissingTag`]; both name `package` in the command that
    /// they suggest. Nothing is left in the cache when the download fails.
    ///
    /// ```
    /// use knapsac::cache::Cache;
    /// use knapsac::git::Git;
    /// use knapsac::manifest::git_url::GitUrl;
    /// use knapsac::manifest::identifiers::PackageName;
    /// use knapsac::testing::{TestDir, no_output};
    ///
    /// let dir = TestDir::new();
    /// let remote = dir.bare_remote("remote", &[("README", "A package\n")]);
    /// dir.tag(&remote, "v1.0.0", false);
    /// let output = no_output();
    /// let git = Git::new(&output);
    /// let url = GitUrl::new(remote.to_str().unwrap()).unwrap();
    /// let tag = git.list_tags(&url).unwrap().remove(0);
    /// let cache = Cache::open(&dir.path().join("cache"), &output).unwrap();
    /// let package = PackageName::new("readme").unwrap();
    /// let entry = cache
    ///     .download_tag(&git, &url, &tag.name, &tag.commit, &package, &output)
    ///     .unwrap();
    /// assert!(entry.join("README").is_file());
    /// ```
    pub fn download_tag(
        &self,
        git: &Git,
        url: &GitUrl,
        tag: &RefName,
        commit: &Commit,
        package: &PackageName,
        output: &Output,
    ) -> Result<PathBuf, CacheError> {
        self.download(git, url, commit, output, |tmp| {
            let found = git.fetch_tag(&tmp.git, url, tag)?;
            check_tag(url, tag, commit, package, found)
        })
    }

    /// Makes the source entry `src/<repo-key>/<commit>` of the repository at
    /// `url` by fetching the commit itself, as for a dependency on a branch
    /// or a commit, and returns its absolute path.
    ///
    /// If the entry exists, it is used without contacting the remote. Nothing
    /// is left in the cache when the download fails.
    pub fn download_commit(
        &self,
        git: &Git,
        url: &GitUrl,
        commit: &Commit,
        output: &Output,
    ) -> Result<PathBuf, CacheError> {
        self.download(git, url, commit, output, |tmp| {
            let found = git.fetch_commit(&tmp.git, url, commit)?;
            check_commit(url, commit, found)
        })
    }

    /// Makes the source entry of `commit`, as in "Making an entry": creates
    /// the bare repository `tmp/<entry>.git`, lets `fetch` fetch the commit
    /// into it and check it, and writes the commit's files into
    /// `tmp/<entry>`.
    fn download(
        &self,
        git: &Git,
        url: &GitUrl,
        commit: &Commit,
        output: &Output,
        fetch: impl FnOnce(&TmpPaths) -> Result<(), CacheError>,
    ) -> Result<PathBuf, CacheError> {
        let entry = Entry::source(&RepoKey::new(url), commit);
        let short = &commit.as_str()[..8];
        let activity = format!("downloads {url} {short}…");
        self.make_entry(&entry, &activity, output, |tmp| {
            git.init_bare(&tmp.git)?;
            fetch(tmp)?;
            file_access::create_dir(&tmp.entry)?;
            git.checkout(&tmp.git, &tmp.entry, commit)?;
            Ok(())
        })
    }
}

/// Checks the commit that the tag `tag` of `url` points to, `found`, or
/// `None` if the remote has no such tag, against the expected `commit`:
/// [`CacheError::MovedTag`] or [`CacheError::MissingTag`], which name
/// `package` in the command that they suggest.
pub(crate) fn check_tag(
    url: &GitUrl,
    tag: &RefName,
    commit: &Commit,
    package: &PackageName,
    found: Option<Commit>,
) -> Result<(), CacheError> {
    let expected = || {
        Box::new(ExpectedTag {
            url: url.to_string(),
            tag: tag.clone(),
            commit: commit.clone(),
            package: package.clone(),
        })
    };
    match found {
        Some(found) if found == *commit => Ok(()),
        Some(found) => Err(CacheError::MovedTag {
            expected: expected(),
            found,
        }),
        None => Err(CacheError::MissingTag {
            expected: expected(),
        }),
    }
}

/// Checks that a fetch of the commit `commit` of `url` gave that commit.
pub(super) fn check_commit(url: &GitUrl, commit: &Commit, found: Commit) -> Result<(), CacheError> {
    if found == *commit {
        Ok(())
    } else {
        Err(CacheError::OtherCommit {
            url: url.to_string(),
            expected: commit.clone(),
            found,
        })
    }
}
