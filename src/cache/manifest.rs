//! Reading the configuration of a version into a manifest entry (see
//! "Reading the configuration of a version" in `doc/design/central-cache.md`).

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use super::download::{check_commit, check_tag};
use super::keys::RepoKey;
use super::{Cache, CacheError, Entry, exists};
use crate::file_access::{self, FileAccessError};
use crate::git::Git;
use crate::manifest::configuration::{Configuration, FILE_NAME, PackagePath};
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::{Commit, PackageName, RefName};
use crate::output::Output;

/// The `KnapSaC.toml` files of a repository at one commit: the one in the
/// root, and that of each package that the root's `[packages]` lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Each file by the directory that holds it, relative to the root of the
    /// repository, with `.` for the root.
    files: BTreeMap<PackagePath, ManifestFile>,
}

/// What a [`Manifest`] knows about one `KnapSaC.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestFile {
    /// The file's contents, as they are in the repository.
    Contents(Vec<u8>),
    /// The commit has no such file, or a directory on the way is missing.
    Missing,
    /// This part of the path, the file itself or a directory on the way, is
    /// a symbolic link, which makes the file not valid (see "Symbolic links
    /// in downloaded code" in `doc/design/central-cache.md`).
    SymbolicLink(PackagePath),
    /// This part of the path is neither a symbolic link nor what it must be,
    /// a directory on the way or a file at the end, such as a submodule. This
    /// makes the file not valid.
    WrongType(PackagePath),
}

impl Manifest {
    /// The root `KnapSaC.toml`.
    pub fn root(&self) -> &ManifestFile {
        &self.files[&root_dir()]
    }

    /// The `KnapSaC.toml` in the directory `dir`, relative to the root of the
    /// repository, or `None` if the root's `[packages]` does not list `dir`.
    /// `.` gives the root's.
    ///
    /// A root `KnapSaC.toml` that is not valid lists no directories.
    pub fn file(&self, dir: &PackagePath) -> Option<&ManifestFile> {
        self.files.get(dir)
    }
}

impl Cache {
    /// Reads the `KnapSaC.toml` files of the repository at `url` at the tag
    /// `tag`, which should point to `commit`, through the manifest entry
    /// `manifest/<repo-key>/<commit>`.
    ///
    /// If the source entry of the commit exists, the files are read there,
    /// and no manifest entry is made. Otherwise, if the manifest entry
    /// exists, it is read without contacting the remote. Otherwise the tag
    /// is fetched without the contents of files into `tmp/<entry>.git`, and
    /// only the `KnapSaC.toml` files that the tree lists are read and stored
    /// in the entry. A file that the tree lists but that cannot be read is an
    /// error. The tag is checked as by [`Cache::download_tag`]. Nothing is
    /// left in the cache when this fails.
    ///
    /// A symbolic link or another type on the way to a file is only known
    /// when the entry is made: the entry records nothing for such a file, so
    /// it is [`ManifestFile::Missing`] when the entry is read later.
    ///
    /// ```
    /// use knapsac::cache::Cache;
    /// use knapsac::cache::manifest::ManifestFile;
    /// use knapsac::git::Git;
    /// use knapsac::manifest::git_url::GitUrl;
    /// use knapsac::manifest::identifiers::PackageName;
    /// use knapsac::testing::{TestDir, no_output};
    ///
    /// let dir = TestDir::new();
    /// let toml = "[package]\nname = \"fft\"\n";
    /// let remote = dir.bare_remote("remote", &[("KnapSaC.toml", toml)]);
    /// dir.tag(&remote, "v1.0.0", false);
    /// let output = no_output();
    /// let git = Git::new(&output);
    /// let url = GitUrl::new(remote.to_str().unwrap()).unwrap();
    /// let tag = git.list_tags(&url).unwrap().remove(0);
    /// let cache = Cache::open(&dir.path().join("cache"), &output).unwrap();
    /// let package = PackageName::new("fft").unwrap();
    /// let manifest = cache
    ///     .manifest_tag(&git, &url, &tag.name, &tag.commit, &package, &output)
    ///     .unwrap();
    /// assert_eq!(manifest.root(), &ManifestFile::Contents(toml.as_bytes().to_vec()));
    /// ```
    pub fn manifest_tag(
        &self,
        git: &Git,
        url: &GitUrl,
        tag: &RefName,
        commit: &Commit,
        package: &PackageName,
        output: &Output,
    ) -> Result<Manifest, CacheError> {
        self.manifest(git, url, commit, output, |git_dir| {
            let found = git.fetch_tag_without_contents(git_dir, tag)?;
            check_tag(url, tag, commit, package, found)
        })
    }

    /// Reads the `KnapSaC.toml` files of the repository at `url` at the
    /// commit `commit`, as [`Cache::manifest_tag`] does, but fetches the
    /// commit itself, as for a dependency on a branch or a commit.
    pub fn manifest_commit(
        &self,
        git: &Git,
        url: &GitUrl,
        commit: &Commit,
        output: &Output,
    ) -> Result<Manifest, CacheError> {
        self.manifest(git, url, commit, output, |git_dir| {
            let found = git.fetch_commit_without_contents(git_dir, commit)?;
            check_commit(url, commit, found)
        })
    }

    /// Reads the files from the source entry or the manifest entry of
    /// `commit`, or makes the manifest entry: creates the partial clone
    /// `tmp/<entry>.git`, lets `fetch` fetch the commit into it and check
    /// it, and reads the files from the commit's tree.
    fn manifest(
        &self,
        git: &Git,
        url: &GitUrl,
        commit: &Commit,
        output: &Output,
        fetch: impl FnOnce(&Path) -> Result<(), CacheError>,
    ) -> Result<Manifest, CacheError> {
        let repo = RepoKey::new(url);
        let source = self.entry_path(&Entry::source(&repo, commit));
        if exists(&source)? {
            return read_manifest(&DirTree(source));
        }
        let entry = Entry::manifest(&repo, commit);
        let short = &commit.as_str()[..8];
        let activity = format!("reads the configuration of {url} {short}…");
        let mut made = None;
        let path = self.make_entry(&entry, &activity, output, |tmp| {
            git.init_partial(&tmp.git, url)?;
            fetch(&tmp.git)?;
            let manifest = read_manifest(&GitTree {
                git,
                git_dir: &tmp.git,
                commit,
            })?;
            file_access::create_dir(&tmp.entry)?;
            for (dir, file) in &manifest.files {
                if let ManifestFile::Contents(contents) = file {
                    let path = dir.join(FILE_NAME).in_dir(&tmp.entry);
                    if let Some(parent) = path.parent() {
                        file_access::create_dir_all(parent)?;
                    }
                    file_access::write(&path, contents)?;
                }
            }
            made = Some(manifest);
            Ok::<(), CacheError>(())
        })?;
        match made {
            Some(manifest) => Ok(manifest),
            // The entry existed, or another process made it.
            None => read_manifest(&DirTree(path)),
        }
    }
}

/// The directory of the root `KnapSaC.toml`.
fn root_dir() -> PackagePath {
    PackagePath::new(".").expect("`.` is a valid path")
}

/// What a path in a tree is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Missing,
    Directory,
    File,
    SymbolicLink,
    Other,
}

/// The files of a repository at one commit, in Git or on disk.
trait Tree {
    /// What `path` is, without following a symbolic link. Its parent is a
    /// directory.
    fn kind(&self, path: &PackagePath) -> Result<Kind, CacheError>;

    /// The contents of the file `path`, which [`Tree::kind`] says is a file.
    fn read(&self, path: &PackagePath) -> Result<Vec<u8>, CacheError>;
}

/// The tree of a commit in a repository.
struct GitTree<'a> {
    git: &'a Git<'a>,
    git_dir: &'a Path,
    commit: &'a Commit,
}

impl Tree for GitTree<'_> {
    fn kind(&self, path: &PackagePath) -> Result<Kind, CacheError> {
        let mode = self
            .git
            .tree_mode(self.git_dir, self.commit, path.as_str())?;
        Ok(match mode.as_deref() {
            None => Kind::Missing,
            Some("040000") => Kind::Directory,
            Some("100644" | "100755") => Kind::File,
            Some("120000") => Kind::SymbolicLink,
            Some(_) => Kind::Other,
        })
    }

    fn read(&self, path: &PackagePath) -> Result<Vec<u8>, CacheError> {
        Ok(self
            .git
            .read_file(self.git_dir, self.commit, path.as_str())?)
    }
}

/// The files in a directory: a source entry or a manifest entry.
struct DirTree(PathBuf);

impl Tree for DirTree {
    fn kind(&self, path: &PackagePath) -> Result<Kind, CacheError> {
        match file_access::symlink_metadata(&path.in_dir(&self.0)) {
            Ok(metadata) => {
                let file_type = metadata.file_type();
                Ok(if file_type.is_symlink() {
                    Kind::SymbolicLink
                } else if file_type.is_dir() {
                    Kind::Directory
                } else if file_type.is_file() {
                    Kind::File
                } else {
                    Kind::Other
                })
            }
            Err(FileAccessError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
                Ok(Kind::Missing)
            }
            Err(error) => Err(error.into()),
        }
    }

    fn read(&self, path: &PackagePath) -> Result<Vec<u8>, CacheError> {
        Ok(file_access::read(&path.in_dir(&self.0))?)
    }
}

/// Reads the root `KnapSaC.toml` of `tree`, and that of each directory that
/// its `[packages]` lists, if the root's is valid.
fn read_manifest(tree: &impl Tree) -> Result<Manifest, CacheError> {
    let root = read_file(tree, &root_dir())?;
    let mut files = BTreeMap::new();
    if let ManifestFile::Contents(contents) = &root {
        let configuration = std::str::from_utf8(contents)
            .ok()
            .and_then(|text| Configuration::parse(text, Path::new(FILE_NAME)).ok());
        for dir in configuration.iter().flat_map(|c| c.packages.values()) {
            files.insert(dir.clone(), read_file(tree, dir)?);
        }
    }
    files.insert(root_dir(), root);
    Ok(Manifest { files })
}

/// Reads the `KnapSaC.toml` in `dir`, looking at each part of its path
/// without following symbolic links, and stopping at the first part that is
/// missing or is not what it must be.
fn read_file(tree: &impl Tree, dir: &PackagePath) -> Result<ManifestFile, CacheError> {
    let file = dir.join(FILE_NAME);
    let parts: Vec<&str> = file.parts().collect();
    let mut path = root_dir();
    for (index, part) in parts.iter().enumerate() {
        path = path.join(part);
        let last = index + 1 == parts.len();
        match tree.kind(&path)? {
            Kind::Missing => return Ok(ManifestFile::Missing),
            Kind::SymbolicLink => return Ok(ManifestFile::SymbolicLink(path)),
            Kind::Directory if !last => {}
            Kind::File if last => {}
            _ => return Ok(ManifestFile::WrongType(path)),
        }
    }
    Ok(ManifestFile::Contents(tree.read(&file)?))
}
