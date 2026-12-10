//! Help for tests: [`TestDir`], [`OutputBuffer`], and [`FakeDownload`], the
//! fake of the download of the package index.
//!
//! This module only exists without the feature `real-directories`, so builds
//! for real use do not contain it. Unit tests, documentation tests and the
//! tests of the program in `tests/` can all use it. A failed step of the setup
//! panics, so that the test stops before it can do anything else. Unit tests
//! also have `proptest_config`, the shared configuration of the property tests.

#[cfg(test)]
pub(crate) mod proptest_config;
#[cfg(test)]
mod proptest_config_test;
#[cfg(test)]
mod testing_test;

use std::fs;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::{env, process};

use crate::file_access::{self, git::git_command};
use crate::git::{Git, run_git};

/// The name and e-mail address of the commits that [`TestDir`] makes.
const AUTHOR: [&str; 4] = [
    "-c",
    "user.name=KnapSaC test",
    "-c",
    "user.email=test@knapsac.invalid",
];

/// A new temporary directory for one test, in the
/// [set of test directories](crate::file_access).
///
/// The directory is inside the system's temporary directory and outside every
/// Git repository. It is removed from the set, and from the disk, when this
/// value is dropped, so keep it until the end of the test.
///
/// ```
/// use knapsac::testing::TestDir;
///
/// let dir = TestDir::new();
/// let repository = dir.repository("package", &[("README", "A package\n")]);
/// let output = knapsac::testing::no_output();
/// let git = knapsac::git::Git::new(&output);
/// let root = git.repository_root(&repository).unwrap();
/// assert_eq!(root, Some(repository));
/// ```
#[derive(Debug)]
pub struct TestDir {
    path: PathBuf,
}

impl TestDir {
    /// Creates the directory and adds it to the set of test directories.
    pub fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let temp_dir = env::temp_dir();
        let path = loop {
            let number = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = temp_dir.join(format!("knapsac-test-{}-{number}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("test setup: cannot create `{}`: {error}", path.display()),
            }
        };
        match file_access::add_test_dir(&path) {
            Ok(path) => TestDir { path },
            Err(error) => {
                let _ = fs::remove_dir(&path);
                panic!("test setup: {error}");
            }
        }
    }

    /// The absolute path of the directory, without symbolic links.
    pub fn path(&self) -> &Path {
        &self.path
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
        self.path.join(name)
    }

    /// Creates a file and returns its path. The file must not exist yet.
    pub fn file(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.join(name);
        assert!(
            !expect(file_access::exists(&path)),
            "test setup: `{name}` already exists"
        );
        expect(file_access::write(&path, contents));
        path
    }

    /// Creates a file that can be run, such as a shell script that stands in
    /// for `sac2c`, and returns its path. The file must not exist yet.
    ///
    /// The file is written by `sh`, not by this process. While a process has
    /// a file open for writing, it cannot be run ("Text file busy"), and a
    /// child that another test's thread starts holds a copy of every open
    /// file until it runs its program.
    pub fn program(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.join(name);
        assert!(
            !expect(file_access::exists(&path)),
            "test setup: `{name}` already exists"
        );
        expect(file_access::check_path(&path));
        let status = process::Command::new("sh")
            .args([
                "-c",
                "printf '%s' \"$1\" > \"$2\" && chmod 755 \"$2\"",
                "sh",
                contents,
            ])
            .arg(&path)
            .status();
        match status {
            Ok(status) if status.success() => path,
            Ok(status) => panic!("test setup: cannot write the program `{name}`: {status}"),
            Err(error) => panic!("test setup: cannot run `sh` to write `{name}`: {error}"),
        }
    }

    /// Creates an empty directory and returns its path.
    pub fn dir(&self, name: &str) -> PathBuf {
        let path = self.join(name);
        expect(file_access::create_dir(&path));
        path
    }

    /// Creates a repository with one commit on the branch `main`, which
    /// contains `files`, and returns its root.
    ///
    /// Each file is a relative path and its contents. The commit may be
    /// empty.
    pub fn repository(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let path = self.dir(name);
        init(&path, false);
        assert_eq!(
            expect(Git::new(&no_output()).repository_root(&path)),
            Some(path.clone()),
            "test setup: Git finds another repository root"
        );
        commit(&path.join(".git"), &path, files);
        path
    }

    /// Creates a bare repository with one commit on the branch `main`, which
    /// contains `files`, to use as a remote. Returns its path.
    pub fn bare_remote(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let path = self.dir(name);
        init(&path, true);
        let git_dir = expect(run_git(
            git_command()
                .arg("--git-dir")
                .arg(&path)
                .args(["rev-parse", "--absolute-git-dir"]),
        ));
        assert_eq!(
            Path::new(git_dir.trim_end_matches('\n')),
            path,
            "test setup: Git finds another repository"
        );
        // The files are committed from a separate work tree, which is removed
        // afterwards with the index.
        let work_tree = self.path.join(format!(".{name}.files"));
        expect(file_access::create_dir(&work_tree));
        commit(&path, &work_tree, files);
        expect(file_access::remove_dir_all(&work_tree));
        expect(file_access::remove_file(&path.join("index")));
        path
    }

    /// Commits on top of `HEAD` of the bare repository `remote`, made by
    /// [`bare_remote`](TestDir::bare_remote), a commit that holds only
    /// `files`, as `bare_remote` does for its first commit.
    pub fn new_commit(&self, remote: &Path, files: &[(&str, &str)]) {
        let name = remote
            .file_name()
            .and_then(|name| name.to_str())
            .expect("test setup: the remote has a name");
        let work_tree = self.path.join(format!(".{name}.files"));
        expect(file_access::create_dir(&work_tree));
        commit(remote, &work_tree, files);
        expect(file_access::remove_dir_all(&work_tree));
        expect(file_access::remove_file(&remote.join("index")));
    }

    /// Tags the commit `HEAD` of the repository `git_dir` (the `.git` of a
    /// [`repository`](TestDir::repository), or a
    /// [`bare_remote`](TestDir::bare_remote)) as `name`: an annotated tag
    /// with a message if `annotated`, else a lightweight one.
    pub fn tag(&self, git_dir: &Path, name: &str, annotated: bool) {
        expect(file_access::check_path(git_dir));
        let mut command = git_command();
        command
            .arg("--git-dir")
            .arg(git_dir)
            .args(AUTHOR)
            .arg("tag");
        if annotated {
            command.args(["--annotate", "--message", "Test tag"]);
        }
        expect(run_git(command.args(["--end-of-options", name, "HEAD"])));
    }

    /// Creates `sac2c`, a stand-in for `sac2c` that prints the given
    /// settings for `sac2c -t <target> -C <name>`, each a name and its value,
    /// and returns its path. For `sac2c -V` it prints the file
    /// `sac2c-version`, and for `sac2c -t <target> -prsc` the file
    /// `sac2c-prsc`, both in this directory, which the test writes and may
    /// change between calls. Another setting or call fails, and so does one
    /// of these without its file.
    ///
    /// For a call that ends with `-M <file>`, it reads `<file>` as `sac2c -M`
    /// would, but only line by line: a line that starts with `#signal` kills
    /// it with `SIGKILL`; one that starts with `#error` is written to
    /// standard error, and the call fails with exit code 1; otherwise each
    /// line that starts with `use <X>` or `import <X>` gives
    /// `lib<X>Tree<variant><ext>` and `lib<X>Mod<variant><ext>`, with
    /// `VARIANT` and `TREE_DLLEXT` from `settings`, a line
    /// `#pragma linkobj "<file>"` gives `<file>`, and a line
    /// `#pragma linkwith "<name>"` gives `-l<name>`, all sorted by their bytes
    /// and without duplicates. Lines between `#ifdef SAC_TARGET_<t>` and
    /// `#endif`, which do not nest, count only for the target `<t>` that the
    /// call gives with `-t`, and those after `#ifdef` with another macro not
    /// at all.
    ///
    /// For a call with `-o <out>`, it compiles the file that ends the call:
    /// a line that starts with `#compile-error` is written to standard
    /// error, and the call fails with exit code 1. A call with `-cc`, which
    /// compiles a C file, then writes `object of <file>` to `<out>`, and
    /// an empty `<out>` with `.i` instead of `.o`. Otherwise, a line
    /// `#compile-wait <path>` makes it create `<path>.started` and then wait
    /// until `<path>` exists; then a line `#compile-signal <name>` makes it
    /// kill itself with that signal, and a line `#compile-exit <code>` makes
    /// it end with that exit code without compiling. Otherwise it writes the
    /// rest of each line that starts with `#compile-warning ` to standard
    /// error, and, if the file declares `module <X>`, it writes an empty
    /// tree,
    /// `<out>/tree/<TARGET_ENV>/<SBI>/lib<X>Tree<variant><ext>`, and an
    /// empty module library, `<out>/<TARGET_ENV>/<SBI>/lib<X>Mod<variant><ext>`;
    /// else it writes the program `<out>`, a shell script with the lines of
    /// the file that start with `#program `, without that prefix, which can
    /// be run. If the file `sac2c-delay`
    /// of this directory exists, it first waits for the seconds in it. Each
    /// such call appends `start <file>` to `sac2c-compiles.log` when it
    /// starts and `end <file>` when it ends.
    ///
    /// Each call appends to `sac2c.log` its working directory, the names in
    /// it from `ls -A`, one per line, and `SAC_TREE_PATH=<value>`, or
    /// `SAC_TREE_PATH unset`, and to `sac2c-calls.log` its arguments, as one
    /// line separated by spaces.
    pub fn sac2c(&self, settings: &[(&str, &str)]) -> PathBuf {
        let log = self.join("sac2c.log");
        let calls = self.join("sac2c-calls.log");
        let mut script = format!(
            "#!/bin/sh\n{{ pwd; ls -A; if [ \"${{SAC_TREE_PATH+set}}\" ]; then echo \"SAC_TREE_PATH=$SAC_TREE_PATH\"; else echo 'SAC_TREE_PATH unset'; fi; }} >> '{}'\necho \"$*\" >> '{}'\n",
            single_quoted(&log.to_string_lossy()),
            single_quoted(&calls.to_string_lossy())
        );
        let setting = |name: &str| {
            settings
                .iter()
                .find(|(key, _)| *key == name)
                .map_or("", |(_, value)| *value)
        };
        let suffix = format!("{}{}", setting("VARIANT"), setting("TREE_DLLEXT"));
        script.push_str(&format!(
            "previous=; last=\nfor arg in \"$@\"; do previous=$last; last=$arg; done\nif [ \"$previous\" = -M ]; then\n  if grep -q '^#signal' \"$last\"; then kill -KILL $$; fi\n  if grep '^#error' \"$last\" >&2; then exit 1; fi\n  awk -v target=\"$2\" -v suffix='{0}' '\n/^#ifdef[[:space:]]/ {{ skip = ($2 != \"SAC_TARGET_\" target); next }}\n/^#endif/ {{ skip = 0; next }}\nskip {{ next }}\n$1 == \"use\" || $1 == \"import\" {{\n  name = $2\n  sub(/[^A-Za-z0-9_].*/, \"\", name)\n  if (name ~ /^[A-Za-z]/) {{ print \"lib\" name \"Tree\" suffix; print \"lib\" name \"Mod\" suffix }}\n  next\n}}\n$1 == \"#pragma\" && ($2 == \"linkobj\" || $2 == \"linkwith\") {{\n  value = $3\n  gsub(/\"/, \"\", value)\n  if ($2 == \"linkwith\") value = \"-l\" value\n  print value\n}}\n' \"$last\" | LC_ALL=C sort -u\n  exit 0\nfi\n",
            single_quoted(&suffix)
        ));
        let compiles = self.join("sac2c-compiles.log");
        let delay = self.join("sac2c-delay");
        let tree_dir = format!("tree/{}/{}", setting("TARGET_ENV"), setting("SBI"));
        let lib_dir = format!("{}/{}", setting("TARGET_ENV"), setting("SBI"));
        script.push_str(&format!(
            "out=; cc=; previous=\nfor arg in \"$@\"; do if [ \"$previous\" = -o ]; then out=$arg; fi; if [ \"$previous\" = -cc ]; then cc=$arg; fi; previous=$arg; done\nif [ -n \"$out\" ]; then\n  echo \"start $last\" >> '{log}'\n  if grep '^#compile-error' \"$last\" >&2; then echo \"end $last\" >> '{log}'; exit 1; fi\n  if [ -n \"$cc\" ]; then echo \"object of $last\" > \"$out\"; : > \"${{out%.o}}.i\"; echo \"end $last\" >> '{log}'; exit 0; fi\n  wait_for=$(sed -n 's/^#compile-wait //p' \"$last\")\n  if [ -n \"$wait_for\" ]; then : > \"$wait_for.started\"; while [ ! -e \"$wait_for\" ]; do sleep 0.05; done; fi\n  signal=$(sed -n 's/^#compile-signal //p' \"$last\")\n  if [ -n \"$signal\" ]; then kill -s \"$signal\" $$; fi\n  code=$(sed -n 's/^#compile-exit //p' \"$last\")\n  if [ -n \"$code\" ]; then echo \"end $last\" >> '{log}'; exit \"$code\"; fi\n  if [ -f '{delay}' ]; then sleep \"$(cat '{delay}')\"; fi\n  sed -n 's/^#compile-warning //p' \"$last\" >&2\n  module=$(sed -n -E 's/^[[:space:]]*module[[:space:]]+([A-Za-z][A-Za-z0-9_]*).*/\\1/p' \"$last\" | head -n 1)\n  if [ -n \"$module\" ]; then\n    mkdir -p \"$out/{tree}\" \"$out/{lib}\"\n    : > \"$out/{tree}/lib${{module}}Tree{suffix}\"\n    : > \"$out/{lib}/lib${{module}}Mod{suffix}\"\n  else\n    {{ echo '#!/bin/sh'; sed -n 's/^#program //p' \"$last\"; }} > \"$out\"\n    chmod +x \"$out\"\n  fi\n  echo \"end $last\" >> '{log}'\n  exit 0\nfi\n",
            log = single_quoted(&compiles.to_string_lossy()),
            delay = single_quoted(&delay.to_string_lossy()),
            tree = single_quoted(&tree_dir),
            lib = single_quoted(&lib_dir),
            suffix = single_quoted(&suffix),
        ));
        let version = self.join("sac2c-version");
        let configuration = self.join("sac2c-prsc");
        script.push_str(&format!(
            "if [ \"$*\" = -V ]; then exec cat '{}'; fi\nif [ \"$1\" = -t ] && [ \"$3\" = -prsc ] && [ $# = 3 ]; then exec cat '{}'; fi\n",
            single_quoted(&version.to_string_lossy()),
            single_quoted(&configuration.to_string_lossy())
        ));
        script.push_str("if [ \"$1\" = -t ] && [ \"$3\" = -C ]; then\n  case \"$4\" in\n");
        for (name, value) in settings {
            script.push_str(&format!(
                "    '{}') printf '%s\\n' '{}' ;;\n",
                single_quoted(name),
                single_quoted(value)
            ));
        }
        script.push_str("    *) echo \"unknown setting $4\" >&2; exit 1 ;;\n  esac\n  exit 0\nfi\necho \"unexpected call: $*\" >&2\nexit 1\n");
        self.program("sac2c", &script)
    }
}

/// `text`, which goes between single quotes in a shell script, which must
/// not contain a single quote.
fn single_quoted(text: &str) -> &str {
    assert!(
        !text.contains('\''),
        "test setup: `{text}` contains a single quote"
    );
    text
}

impl Default for TestDir {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        // Only the directory that `new` created is removed. Source entries in
        // a cache in it are read-only.
        let _ = file_access::add_owner_write_permission_to_dirs(&self.path);
        let _ = fs::remove_dir_all(&self.path);
        file_access::remove_test_dir(&self.path);
    }
}

/// A stream for an [`Output`](crate::output::Output) in a test, which keeps
/// what is written. Its clones share the text.
///
/// ```
/// use knapsac::output::{Output, Verbosity};
/// use knapsac::testing::OutputBuffer;
///
/// let buffer = OutputBuffer::default();
/// let output = Output::to_writer(Verbosity::Normal, false, Box::new(buffer.clone()));
/// output.status("Finished", "in 0.1s");
/// assert_eq!(buffer.text(), "Finished in 0.1s\n");
/// ```
#[derive(Debug, Clone, Default)]
pub struct OutputBuffer(Arc<Mutex<Vec<u8>>>);

impl OutputBuffer {
    /// What was written so far.
    pub fn text(&self) -> String {
        let bytes = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8(bytes.clone()).expect("the output is UTF-8")
    }
}

impl Write for OutputBuffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut buffer = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        buffer.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A fake of the [download of the package index](crate::index::Download),
/// which gives scripted responses in order and records each request. Its
/// clones share the responses and the requests, so a test keeps one clone
/// to look at the requests after it gives the other away.
///
/// ```
/// use knapsac::index::{Download, Downloaded};
/// use knapsac::testing::FakeDownload;
///
/// let fake = FakeDownload::new(vec![Downloaded::NotModified]);
/// assert_eq!(fake.download("https://example.org/index.toml", Some("\"e1\"")), Downloaded::NotModified);
/// assert_eq!(
///     fake.requests(),
///     [("https://example.org/index.toml".to_string(), Some("\"e1\"".to_string()))]
/// );
/// ```
#[derive(Debug, Clone, Default)]
pub struct FakeDownload(Arc<Mutex<FakeState>>);

#[derive(Debug, Default)]
struct FakeState {
    responses: std::collections::VecDeque<crate::index::Downloaded>,
    requests: Vec<(String, Option<String>)>,
}

impl FakeDownload {
    /// A fake that gives `responses`, one for each request.
    pub fn new(responses: Vec<crate::index::Downloaded>) -> Self {
        FakeDownload(Arc::new(Mutex::new(FakeState {
            responses: responses.into(),
            requests: Vec::new(),
        })))
    }

    /// Each request so far: the URL and its `If-None-Match`.
    pub fn requests(&self) -> Vec<(String, Option<String>)> {
        let state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.requests.clone()
    }
}

impl crate::index::Download for FakeDownload {
    /// The next response.
    ///
    /// # Panics
    ///
    /// If there is none left: the test asked for more requests than it
    /// expected.
    fn download(&self, url: &str, etag: Option<&str>) -> crate::index::Downloaded {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .requests
            .push((url.to_string(), etag.map(str::to_string)));
        state
            .responses
            .pop_front()
            .unwrap_or_else(|| panic!("no response left for the request of {url}"))
    }
}

/// A [`PackageIndex`](crate::index::PackageIndex) without a location, for a
/// test that never needs the index: reading it is the error of a missing
/// `KNAPSAC_INDEX`.
pub fn no_index() -> crate::index::PackageIndex {
    crate::index::PackageIndex::new(
        Err(crate::index::LocationError::Missing),
        Box::new(FakeDownload::default()),
    )
}

/// An [`Output`](crate::output::Output) that prints nothing, for a test that
/// does not look at the messages.
pub fn no_output() -> crate::output::Output {
    crate::output::Output::to_writer(crate::output::Verbosity::Quiet, false, Box::new(io::sink()))
}

fn expect<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    result.unwrap_or_else(|error| panic!("test setup: {error}"))
}

/// Creates a repository in an empty directory, without the user's template.
fn init(path: &Path, bare: bool) {
    expect(file_access::check_path(path));
    let mut command = git_command();
    command.args([
        "-c",
        "init.defaultBranch=main",
        "init",
        "--quiet",
        "--template=",
    ]);
    if bare {
        command.arg("--bare");
    }
    expect(run_git(command.arg("--end-of-options").arg(path)));
}

/// Writes `files` in `work_tree` and commits all of it.
fn commit(git_dir: &Path, work_tree: &Path, files: &[(&str, &str)]) {
    for (name, contents) in files {
        let relative = Path::new(name);
        assert!(
            relative
                .components()
                .all(|component| matches!(component, Component::Normal(_))),
            "test setup: `{name}` is not a relative path without `.` or `..`"
        );
        let path = work_tree.join(relative);
        if let Some(parent) = path.parent() {
            expect(file_access::create_dir_all(parent));
        }
        expect(file_access::write(&path, contents));
    }
    expect(file_access::check_path(git_dir));
    expect(file_access::check_path(work_tree));
    let git = |arguments: &[&str]| {
        let mut command = git_command();
        command
            .arg("--git-dir")
            .arg(git_dir)
            .arg("--work-tree")
            .arg(work_tree)
            .args(AUTHOR)
            .args(arguments);
        expect(run_git(&mut command));
    };
    git(&["add", "--all"]);
    git(&[
        "commit",
        "--quiet",
        "--allow-empty",
        "--no-verify",
        "--message",
        "Test commit",
    ]);
}
