//! Reading the configuration of a version into a manifest entry (see
//! "Reading the configuration of a version" in `doc/design/central-cache.md`).

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use super::download::{check_commit, check_tag};
use super::keys::RepoKey;
use super::{Cache, CacheError, Entry, PartKind, Revision, Use, exists};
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
    /// Each part of the path of a file, the directories on the way and the
    /// file itself, is looked at without following a symbolic link. A
    /// symbolic link, a submodule, or another part that is not what it must
    /// be, is [`CacheError::NotAllowedOnTheWay`], also when the files are
    /// read from the source entry. A part that is missing makes the file
    /// [`ManifestFile::Missing`]. A source entry holds an empty directory for
    /// a submodule, which Git never writes otherwise, so an empty directory
    /// there counts as a submodule.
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
        let revision = Revision::Tag {
            tag: tag.clone(),
            commit: commit.clone(),
        };
        self.manifest(git, url, &revision, output, |git_dir| {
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
        let revision = Revision::Commit(commit.clone());
        self.manifest(git, url, &revision, output, |git_dir| {
            let found = git.fetch_commit_without_contents(git_dir, commit)?;
            check_commit(url, commit, found)
        })
    }

    /// Reads the files from the source entry or the manifest entry of the
    /// commit of `revision`, or makes the manifest entry: creates the partial
    /// clone `tmp/<entry>.git`, lets `fetch` fetch the commit into it and
    /// check it, and reads the files from the commit's tree. Reading the
    /// source entry records its use.
    fn manifest(
        &self,
        git: &Git,
        url: &GitUrl,
        revision: &Revision,
        output: &Output,
        fetch: impl FnOnce(&Path) -> Result<(), CacheError>,
    ) -> Result<Manifest, CacheError> {
        let commit = revision.commit();
        let repo = RepoKey::new(url);
        let at = At { url, revision };
        let source_entry = Entry::source(&repo, commit);
        let source = self.entry_path(&source_entry);
        if exists(&source)? {
            let manifest = read_manifest(&DirTree(source), &at)?;
            self.record_use(&source_entry, Use::Used)?;
            return Ok(manifest);
        }
        let entry = Entry::manifest(&repo, commit);
        let short = &commit.as_str()[..8];
        let activity = format!("reads the configuration of {url} {short}…");
        let mut made = None;
        let path = self.make_entry(&entry, &activity, output, |tmp| {
            git.init_partial(&tmp.git, url)?;
            fetch(&tmp.git)?;
            let manifest = read_manifest(
                &GitTree {
                    git,
                    git_dir: &tmp.git,
                    commit,
                },
                &at,
            )?;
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
            None => read_manifest(&DirTree(path), &at),
        }
    }
}

/// The directory of the root `KnapSaC.toml`.
fn root_dir() -> PackagePath {
    PackagePath::new(".").expect("`.` is a valid path")
}

/// The repository and the version whose files are read, for errors.
struct At<'a> {
    url: &'a GitUrl,
    revision: &'a Revision,
}

/// What a path in a tree is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Missing,
    Directory,
    File,
    /// A part that is neither missing, a directory nor a file.
    Other(PartKind),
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
            Some("120000") => Kind::Other(PartKind::SymbolicLink),
            Some("160000") => Kind::Other(PartKind::Submodule),
            Some(_) => Kind::Other(PartKind::Other),
        })
    }

    fn read(&self, path: &PackagePath) -> Result<Vec<u8>, CacheError> {
        Ok(self
            .git
            .read_file(self.git_dir, self.commit, path.as_str())?)
    }
}

/// The files in a directory: a source entry or a manifest entry. An empty
/// directory is a submodule: Git writes one for a submodule, and stores no
/// empty directories otherwise, and a manifest entry has none.
struct DirTree(PathBuf);

impl Tree for DirTree {
    fn kind(&self, path: &PackagePath) -> Result<Kind, CacheError> {
        match file_access::symlink_metadata(&path.in_dir(&self.0)) {
            Ok(metadata) => {
                let file_type = metadata.file_type();
                Ok(if file_type.is_symlink() {
                    Kind::Other(PartKind::SymbolicLink)
                } else if file_type.is_dir() {
                    if file_access::read_dir(&path.in_dir(&self.0))?.is_empty() {
                        Kind::Other(PartKind::Submodule)
                    } else {
                        Kind::Directory
                    }
                } else if file_type.is_file() {
                    Kind::File
                } else {
                    Kind::Other(PartKind::Other)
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
fn read_manifest(tree: &impl Tree, at: &At) -> Result<Manifest, CacheError> {
    let root = read_file(tree, &root_dir(), at)?;
    let mut files = BTreeMap::new();
    if let ManifestFile::Contents(contents) = &root {
        let configuration = std::str::from_utf8(contents)
            .ok()
            .and_then(|text| Configuration::parse(text, Path::new(FILE_NAME)).ok());
        for dir in configuration.iter().flat_map(|c| c.packages.values()) {
            files.insert(dir.clone(), read_file(tree, dir, at)?);
        }
    }
    files.insert(root_dir(), root);
    Ok(Manifest { files })
}

/// Reads the `KnapSaC.toml` in `dir`, looking at each part of its path
/// without following symbolic links. It stops at the first part that is
/// missing, and gives an error at the first part that is not what it must
/// be.
fn read_file(tree: &impl Tree, dir: &PackagePath, at: &At) -> Result<ManifestFile, CacheError> {
    let file = dir.join(FILE_NAME);
    let parts: Vec<&str> = file.parts().collect();
    let mut path = root_dir();
    for (index, part) in parts.iter().enumerate() {
        path = path.join(part);
        let last = index + 1 == parts.len();
        let found = match tree.kind(&path)? {
            Kind::Missing => return Ok(ManifestFile::Missing),
            Kind::Directory if !last => continue,
            Kind::File if last => continue,
            Kind::Directory => PartKind::Directory,
            Kind::File => PartKind::File,
            Kind::Other(kind) => kind,
        };
        return Err(CacheError::NotAllowedOnTheWay {
            url: at.url.to_string(),
            revision: at.revision.clone(),
            part: path,
            found,
        });
    }
    Ok(ManifestFile::Contents(tree.read(&file)?))
}
