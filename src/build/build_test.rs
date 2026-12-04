use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::{env, process};

use crate::build::{BuildError, BuildIdentity, check_project_dir, utc_time};
use crate::cache::keys::{PackageKey, ShortHash};
use crate::file_access;
use crate::manifest::configuration::PackagePath;
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::{Commit, ModuleName, PackageName};
use crate::sac2c::command_line::{CommandKind, GivenOption, split};
use crate::sac2c::{Sac2c, Sac2cError, Target};
use crate::testing::{TestDir, no_output};

/// A test directory with a stand-in for `sac2c` for the target `host/seq`,
/// whose trees are in `lib/tree/host/seq/`, through `TREEPATH`.
struct Fixture {
    dir: TestDir,
    sac2c: PathBuf,
    trees: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = TestDir::new();
        let lib = dir.dir("lib");
        let trees = lib.join("tree/host/seq");
        file_access::create_dir_all(&trees).unwrap();
        file_access::write(&trees.join("libStdIOTree.so"), "tree").unwrap();
        let sac2c = dir.sac2c(&[
            ("TREE_OUTPUTDIR", ""),
            ("TREEPATH", lib.to_str().unwrap()),
            ("TARGET_ENV", "host"),
            ("SBI", "seq"),
            ("VARIANT", ""),
            ("TREE_DLLEXT", ".so"),
        ]);
        dir.file(
            "sac2c-version",
            "sac2c 2.1.0-PuurGeluk\nbuild-type: RELEASE\n",
        );
        dir.file("sac2c-prsc", "CC: gcc\nCFLAGS: -O2\n");
        Fixture { dir, sac2c, trees }
    }

    /// The identity of a build for `target` with the options of `words`,
    /// with the stand-in at `sac2c` and `SAC_TREE_PATH` set to
    /// `sac_tree_path`.
    fn identity_with(
        &self,
        sac2c: &Path,
        sac_tree_path: Option<&Path>,
        target: &str,
        words: &[&str],
    ) -> BuildIdentity {
        let sac2c = Sac2c::new(
            sac2c.to_path_buf(),
            sac_tree_path.map(|path| path.as_os_str().to_os_string()),
        );
        let target = Target::new(target).unwrap();
        let work = self.dir.join("work");
        let version = sac2c.version(&work, &no_output()).unwrap();
        let configuration = sac2c.configuration(&target, &work, &no_output()).unwrap();
        let found = sac2c.found_modules(&target, &work, &no_output()).unwrap();
        BuildIdentity::new(&target, &options(words), &version, &configuration, &found)
    }

    /// The identity for `seq` with the options of `words`.
    fn identity(&self, words: &[&str]) -> BuildIdentity {
        self.identity_with(&self.sac2c, None, "seq", words)
    }
}

/// The options of `sac2c` in `words`, as on the command line.
fn options(words: &[&str]) -> Vec<GivenOption> {
    let words: Vec<OsString> = words.iter().map(OsString::from).collect();
    split(&words, CommandKind::Build, &|_| false, Path::new("/p"))
        .unwrap()
        .options
}

#[test]
fn the_same_inputs_give_the_same_identity() {
    let fixture = Fixture::new();
    let first = fixture.identity(&["-O3", "-check", "c"]);
    let second = fixture.identity(&["-O3", "-check", "c"]);
    assert_eq!(first, second);
    assert_eq!(first.hash(), second.hash());
    assert_eq!(first.inputs(), second.inputs());
    assert_eq!(first.target().as_str(), "seq");
    assert_eq!(first.hash().as_str().len(), 16);
}

#[test]
fn another_path_to_the_same_sac2c_gives_the_same_identity() {
    let fixture = Fixture::new();
    let other = fixture.dir.dir("bin").join("sac2c-link");
    std::os::unix::fs::symlink(&fixture.sac2c, &other).unwrap();
    let identity = fixture.identity(&["-O3"]);
    assert_eq!(
        fixture.identity_with(&other, None, "seq", &["-O3"]),
        identity
    );
}

#[test]
fn a_changed_configuration_gives_another_identity() {
    let fixture = Fixture::new();
    let before = fixture.identity(&[]);
    file_access::write(&fixture.dir.join("sac2c-prsc"), "CC: gcc\nCFLAGS: -O3\n").unwrap();
    assert_ne!(fixture.identity(&[]).hash(), before.hash());
}

#[test]
fn a_changed_version_or_target_gives_another_identity() {
    let fixture = Fixture::new();
    let before = fixture.identity(&[]);
    assert_ne!(
        fixture
            .identity_with(&fixture.sac2c, None, "seq_checks", &[])
            .hash(),
        before.hash()
    );
    file_access::write(
        &fixture.dir.join("sac2c-version"),
        "sac2c 2.1.0-PuurGeluk-1-g0665\nbuild-type: RELEASE\n",
    )
    .unwrap();
    assert_ne!(fixture.identity(&[]).hash(), before.hash());
}

#[test]
fn options_count_in_their_order_except_those_that_only_change_the_output() {
    let fixture = Fixture::new();
    let plain = fixture.identity(&["-O3", "-check", "c"]);
    for other in [
        &["-O2", "-check", "c"][..],
        &["-check", "c", "-O3"],
        &["-O3"],
        &["-O3", "-check", "c", "-DFOO"],
    ] {
        assert_ne!(fixture.identity(other).hash(), plain.hash(), "{other:?}");
    }
    for same in [
        &["-v", "1", "-O3", "-check", "c"][..],
        &["-O3", "-printstart", "1", "-check", "c", "-v3"],
        &["-O", "3", "-check", "c"],
        &["-O3", "-checkc"],
    ] {
        assert_eq!(fixture.identity(same), plain, "{same:?}");
    }
}

#[test]
fn a_changed_tree_gives_another_identity() {
    let fixture = Fixture::new();
    let before = fixture.identity(&[]);
    // Another size.
    file_access::write(&fixture.trees.join("libStdIOTree.so"), "a new tree").unwrap();
    let resized = fixture.identity(&[]);
    assert_ne!(resized.hash(), before.hash());
    // Another tree.
    file_access::write(&fixture.trees.join("libArrayTree.so"), "").unwrap();
    let added = fixture.identity(&[]);
    assert_ne!(added.hash(), resized.hash());
    // Another time of change, with the same size.
    let tree = fixture.trees.join("libArrayTree.so");
    let file = fs::File::options().write(true).open(&tree).unwrap();
    file.set_modified(std::time::UNIX_EPOCH).unwrap();
    assert_ne!(fixture.identity(&[]).hash(), added.hash());
}

/// A temporary directory that is not in the set of test directories, made
/// with `std`, for trees that `sac2c` finds outside the test directory.
struct Outside {
    path: PathBuf,
}

impl Outside {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let number = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            env::temp_dir().join(format!("knapsac-outside-build-{}-{number}", process::id()));
        fs::create_dir(&path).unwrap();
        Outside {
            path: fs::canonicalize(path).unwrap(),
        }
    }
}

impl Drop for Outside {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn a_changed_tree_outside_the_test_directory_gives_another_identity() {
    let fixture = Fixture::new();
    let outside = Outside::new();
    let trees = outside.path.join("tree/host/seq");
    fs::create_dir_all(&trees).unwrap();
    fs::write(trees.join("libFftTree.so"), "tree").unwrap();
    assert!(matches!(
        file_access::check_path(&outside.path),
        Err(file_access::FileAccessError::Outside { .. })
    ));
    let identity =
        |fixture: &Fixture| fixture.identity_with(&fixture.sac2c, Some(&outside.path), "seq", &[]);
    let before = identity(&fixture);
    assert_ne!(before.hash(), fixture.identity(&[]).hash());
    fs::write(trees.join("libFftTree.so"), "a new tree").unwrap();
    let resized = identity(&fixture);
    assert_ne!(resized.hash(), before.hash());
    fs::write(trees.join("libBlasTree.so"), "").unwrap();
    assert_ne!(identity(&fixture).hash(), resized.hash());
}

#[test]
fn each_call_runs_in_an_empty_directory_that_is_removed_afterwards() {
    let fixture = Fixture::new();
    let work = fixture.dir.join("work");
    // A leftover of an interrupted run.
    file_access::create_dir(&work).unwrap();
    file_access::write(&work.join("tree"), "").unwrap();
    let sac2c = Sac2c::new(fixture.sac2c.clone(), None);
    let version = sac2c.version(&work, &no_output()).unwrap();
    assert_eq!(version, "sac2c 2.1.0-PuurGeluk\nbuild-type: RELEASE\n");
    assert!(!file_access::exists(&work).unwrap());
    let configuration = sac2c
        .configuration(&Target::new("seq").unwrap(), &work, &no_output())
        .unwrap();
    assert_eq!(configuration, b"CC: gcc\nCFLAGS: -O2\n");
    assert!(!file_access::exists(&work).unwrap());
    let log = file_access::read_to_string(&fixture.dir.join("sac2c.log")).unwrap();
    let call = format!("{}\nSAC_TREE_PATH unset\n", work.display());
    assert_eq!(log, call.repeat(2));
}

#[test]
fn a_failed_call_gives_its_output() {
    let fixture = Fixture::new();
    file_access::remove_file(&fixture.dir.join("sac2c-prsc")).unwrap();
    let sac2c = Sac2c::new(fixture.sac2c.clone(), None);
    let work = fixture.dir.join("work");
    let error = sac2c
        .configuration(&Target::new("mt_pth").unwrap(), &work, &no_output())
        .unwrap_err();
    assert!(matches!(error, Sac2cError::Failed { .. }), "{error:?}");
    assert!(
        error
            .to_string()
            .starts_with("`sac2c -t mt_pth -prsc` failed"),
        "{error}"
    );
    assert!(!error.details().is_empty());
    assert!(!file_access::exists(&work).unwrap());

    file_access::write(&fixture.dir.join("sac2c-version"), [0xff, b'\n']).unwrap();
    let error = sac2c.version(&work, &no_output()).unwrap_err();
    assert!(matches!(error, Sac2cError::NotUtf8 { .. }), "{error:?}");
    assert_eq!(
        error.to_string(),
        "`sac2c -V` gives output that is not UTF-8"
    );
}

#[test]
fn a_project_directory_with_whitespace_or_a_forbidden_character_is_refused() {
    for (path, character) in [
        ("/home/me/my matrix", ' '),
        ("/home/me/matrix\t", '\t'),
        ("/home/me/m$x", '$'),
        ("/home/me/(m)", '('),
        ("/home/me/~m", '~'),
    ] {
        let error = check_project_dir(Path::new(path)).unwrap_err();
        assert!(
            matches!(&error, BuildError::ForbiddenCharacter { path: given, character: c } if given == Path::new(path) && *c == character),
            "{path}: {error:?}"
        );
    }
    let error = check_project_dir(Path::new("/home/me/my matrix")).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the project's directory `/home/me/my matrix` contains the character ' ', which `sac2c` cannot pass to the linker"
    );
    assert_eq!(
        error.details(),
        ["Move the project to a directory without it."]
    );
    for path in ["/home/me/matrix", "/home/me/a-b_c.d/e+f@g,h=i%j"] {
        assert!(check_project_dir(Path::new(path)).is_ok(), "{path}");
    }
    assert!(check_project_dir(Path::new(OsStr::new("/home/me/x"))).is_ok());
}

#[test]
fn every_input_of_a_build_key_changes_it() {
    let fixture = Fixture::new();
    let identity = fixture.identity(&[]);
    let url = |text: &str| GitUrl::new(text).unwrap();
    let fft = PackageKey::new(
        &PackageName::new("fft").unwrap(),
        &url("https://gitlab.com/sac/fft"),
    );
    let commit = |digit: &str| Commit::new(&digit.repeat(40)).unwrap();
    let dir = |path: &str| PackagePath::new(path).unwrap();
    let module = |name: &str| ModuleName::new(name).unwrap();
    let used = ShortHash::of(b"Twiddle");
    let base = identity.build_key(&fft, &commit("a"), &dir("."), &module("Fft"), &[&used]);
    assert_eq!(base.as_str().len(), 16);
    assert_eq!(
        identity.build_key(&fft, &commit("a"), &dir("."), &module("Fft"), &[&used]),
        base
    );
    let other_package = PackageKey::new(
        &PackageName::new("fft").unwrap(),
        &url("https://gitlab.com/other/fft"),
    );
    let others = [
        identity.build_key(
            &other_package,
            &commit("a"),
            &dir("."),
            &module("Fft"),
            &[&used],
        ),
        identity.build_key(&fft, &commit("b"), &dir("."), &module("Fft"), &[&used]),
        identity.build_key(
            &fft,
            &commit("a"),
            &dir("libs/fft"),
            &module("Fft"),
            &[&used],
        ),
        identity.build_key(&fft, &commit("a"), &dir("."), &module("Plot"), &[&used]),
        identity.build_key(&fft, &commit("a"), &dir("."), &module("Fft"), &[]),
        fixture.identity(&["-O3"]).build_key(
            &fft,
            &commit("a"),
            &dir("."),
            &module("Fft"),
            &[&used],
        ),
        fixture
            .identity_with(&fixture.sac2c, None, "mt_pth", &[])
            .build_key(&fft, &commit("a"), &dir("."), &module("Fft"), &[&used]),
    ];
    for (i, other) in others.iter().enumerate() {
        assert_ne!(*other, base, "input {i}");
    }
    // The build identity's own hash is not a build key.
    assert_ne!(identity.hash(), base);
}

#[test]
fn times_of_change_are_written_in_utc_with_a_fraction_only_if_there_is_one() {
    use std::time::{Duration, UNIX_EPOCH};

    assert_eq!(utc_time(UNIX_EPOCH), "1970-01-01T00:00:00Z");
    assert_eq!(
        utc_time(UNIX_EPOCH + Duration::new(951_825_661, 0)),
        "2000-02-29T12:01:01Z"
    );
    assert_eq!(
        utc_time(UNIX_EPOCH + Duration::new(1_796_342_399, 250_000_000)),
        "2026-12-03T23:59:59.25Z"
    );
    assert_eq!(
        utc_time(UNIX_EPOCH + Duration::new(0, 1)),
        "1970-01-01T00:00:00.000000001Z"
    );
    assert_eq!(
        utc_time(UNIX_EPOCH - Duration::new(0, 500_000_000)),
        "1969-12-31T23:59:59.5Z"
    );
}
