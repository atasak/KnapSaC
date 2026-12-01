//! Temporary directories and Git repositories for KnapSaC's tests.
//!
//! Only tests use this crate. Unlike `#[cfg(test)]` code, it can also be used in
//! documentation tests. A failed check panics, so that the test stops before it
//! can change anything outside its own directory.

#![forbid(unsafe_code)]

use git2::{Config, ErrorCode, Repository, RepositoryInitOptions, Signature, Time};
use std::fs;
use std::path::{Component, Path, PathBuf};
use tempfile::TempDir;
use url::Url;

#[cfg(test)]
mod lib_test;

/// A new temporary directory outside every repository, for one test.
///
/// The directory is removed when this value is dropped, so keep it until the end
/// of the test.
pub struct TestDir {
    root: PathBuf,
    _dir: TempDir,
}

impl TestDir {
    /// Creates the directory and checks that it is outside every repository.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let dir = tempfile::Builder::new()
            .prefix("knapsac-test-")
            .tempdir()
            .expect("test setup: cannot create a temporary directory");
        // Git resolves symbolic links, so the paths must be resolved too.
        let root = dir
            .path()
            .canonicalize()
            .expect("test setup: cannot resolve the temporary directory");
        assert_no_repository(&root);
        TestDir { root, _dir: dir }
    }

    /// The absolute path of the directory, without symbolic links.
    pub fn path(&self) -> &Path {
        &self.root
    }

    /// The path of `name` in the directory. This does not create anything.
    ///
    /// `name` must be a single file or directory name.
    pub fn join(&self, name: &str) -> PathBuf {
        let mut components = Path::new(name).components();
        let is_single_name = matches!(
            (components.next(), components.next()),
            (Some(Component::Normal(part)), None) if part == name
        );
        assert!(is_single_name, "test setup: `{name}` is not a single name");
        self.root.join(name)
    }

    /// Creates a file and returns its path. The file must not exist yet.
    pub fn file(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.join(name);
        assert!(!path.exists(), "test setup: `{name}` already exists");
        fs::write(&path, contents).expect("test setup: cannot write a file");
        path
    }

    /// Creates an empty directory and returns its path.
    pub fn directory(&self, name: &str) -> PathBuf {
        let path = self.join(name);
        fs::create_dir(&path).expect("test setup: cannot create a directory");
        path
    }

    /// Creates a repository without commits or remotes, and returns its root.
    pub fn repository(&self, name: &str) -> PathBuf {
        let path = self.directory(name);
        init(&path, false);
        assert_repository_root(&path, &path);
        path
    }

    /// Creates a local repository to clone from, and returns its `file` URL.
    ///
    /// It is a bare repository with one commit, which contains one file. This
    /// panics if this repository's Git settings, which include the user's, could
    /// make a clone use another location.
    ///
    /// **Limit:** this does not check conditional settings (`includeIf`) that only
    /// apply to the clone. libgit2 compares their conditions with each repository's
    /// own Git directory and `HEAD`. Such a setting could still make the clone use
    /// another location, including the network, or write outside the [`TestDir`].
    /// This needs unusual settings, so the risk is accepted.
    pub fn remote(&self, name: &str, file_name: &str, contents: &str) -> Url {
        let path = self.directory(name);
        let repository = init(&path, true);
        assert_bare_repository(&path);

        // Git's settings do not change files that are stored in this way.
        let blob = repository
            .blob(contents.as_bytes())
            .expect("test setup: cannot store a file");
        let mut builder = repository
            .treebuilder(None)
            .expect("test setup: cannot create a tree");
        builder
            .insert(file_name, blob, 0o100644)
            .expect("test setup: cannot add a file to the tree");
        let tree = builder.write().expect("test setup: cannot store the tree");
        let tree = repository
            .find_tree(tree)
            .expect("test setup: cannot find the tree");
        let author = Signature::new("KnapSaC test", "test@example.com", &Time::new(0, 0))
            .expect("test setup: cannot create a signature");
        repository
            .commit(Some("HEAD"), &author, &author, "Test commit", &tree, &[])
            .expect("test setup: cannot commit");

        let url = Url::from_file_path(&path).expect("test setup: cannot create a URL");
        // The repository's configuration also contains the user's settings. It
        // only includes conditional settings that apply to this repository.
        let config = repository
            .config()
            .expect("test setup: cannot read Git's settings");
        assert_safe_to_clone(&config, &url);
        assert_bare_repository(&path);
        url
    }
}

/// Checks that Git finds the repository with the given root from `path`.
pub fn assert_repository_root(path: &Path, root: &Path) {
    let repository = Repository::discover(path).expect("test setup: Git finds no repository");
    assert_eq!(
        repository.workdir(),
        Some(root),
        "test setup: Git finds another repository root"
    );
    assert_eq!(
        repository.path(),
        root.join(".git"),
        "test setup: Git finds another repository"
    );
}

/// Checks that Git finds no repository in an existing directory or its parents.
pub fn assert_no_repository(directory: &Path) {
    // Git gives the same error if the directory itself is missing.
    assert!(directory.is_dir(), "test setup: the directory is missing");
    match Repository::discover(directory) {
        Ok(found) => panic!(
            "test setup: `{}` is in the repository `{}`",
            directory.display(),
            found.path().display()
        ),
        Err(error) => assert_eq!(
            error.code(),
            ErrorCode::NotFound,
            "test setup: Git cannot search for a repository: {error}"
        ),
    }
}

/// Checks that Git finds the bare repository at `path`.
fn assert_bare_repository(path: &Path) {
    let repository = Repository::discover(path).expect("test setup: Git finds no repository");
    assert!(
        repository.is_bare(),
        "test setup: the repository is not bare"
    );
    assert_eq!(
        repository.path(),
        path,
        "test setup: Git finds another repository"
    );
}

/// Creates a repository in an empty directory that is outside every repository.
///
/// It does not use the user's template or default branch.
fn init(path: &Path, bare: bool) -> Repository {
    assert_no_repository(path);
    let mut options = RepositoryInitOptions::new();
    options
        .bare(bare)
        .no_reinit(true)
        .external_template(false)
        .initial_head("main");
    Repository::init_opts(path, &options).expect("test setup: cannot create a repository")
}

/// Checks that the settings in `config` cannot make a clone of `url` use other
/// locations. [`TestDir::remote`] describes the limit of this check.
fn assert_safe_to_clone(config: &Config, url: &Url) {
    let entries = config
        .entries(None)
        .expect("test setup: cannot list Git's settings");
    for entry in &entries {
        let entry = entry.expect("test setup: cannot read a Git setting");
        if !entry.has_value() {
            continue;
        }
        assert!(
            !changes_clone(entry.name_bytes(), entry.value_bytes(), url),
            "test setup: a Git setting makes it unsafe to clone: {}",
            String::from_utf8_lossy(entry.name_bytes())
        );
    }
}

/// Whether a Git setting changes where a clone of `url` reads or writes files.
///
/// libgit2 gives the first and last part of the name in lower case.
fn changes_clone(name: &[u8], value: &[u8], url: &Url) -> bool {
    let redirects = name.starts_with(b"url.")
        && name.ends_with(b".insteadof")
        && url.as_str().as_bytes().starts_with(value);
    redirects || name == b"core.worktree"
}
