use std::ffi::{OsStr, OsString};
use std::path::{Component, Path, PathBuf};

use crate::file_access;
use crate::manifest::identifiers::ModuleName;
use crate::sac2c::{FoundModule, FoundModules, Sac2c, Sac2cError, Sac2cOrigin, Target, find_sac2c};
use crate::testing::{TestDir, no_output};

const SCRIPT: &str = "#!/bin/sh\n";

fn os(value: &Path) -> &OsStr {
    value.as_os_str()
}

#[test]
fn the_option_comes_before_the_variable_and_that_before_path() {
    let dir = TestDir::new();
    let option = dir.program("sac2c-option", SCRIPT);
    let variable = dir.program("sac2c-variable", SCRIPT);
    let in_path = dir.program("sac2c", SCRIPT);
    let search_path = os(dir.path());
    let find = |option, variable| find_sac2c(option, variable, search_path, dir.path()).unwrap();
    assert_eq!(find(Some(os(&option)), Some(os(&variable))), option);
    assert_eq!(find(None, Some(os(&variable))), variable);
    assert_eq!(find(None, None), in_path);
}

#[test]
fn an_empty_variable_counts_as_not_set() {
    let dir = TestDir::new();
    let in_path = dir.program("sac2c", SCRIPT);
    let found = find_sac2c(None, Some(OsStr::new("")), os(dir.path()), dir.path()).unwrap();
    assert_eq!(found, in_path);
}

#[test]
fn a_name_without_a_slash_is_looked_up_in_path() {
    let dir = TestDir::new();
    let empty = dir.dir("empty");
    let sac2c_d = dir.program("sac2c_d", SCRIPT);
    let search_path = std::env::join_paths([empty.as_path(), dir.path()]).unwrap();
    for (option, variable) in [(Some("sac2c_d"), None), (None, Some("sac2c_d"))] {
        let found = find_sac2c(
            option.map(OsStr::new),
            variable.map(OsStr::new),
            &search_path,
            dir.path(),
        )
        .unwrap();
        assert_eq!(found, sac2c_d);
    }
}

#[test]
fn a_name_is_also_found_in_a_directory_outside_the_test_directory() {
    let dir = TestDir::new();
    let found = find_sac2c(
        Some(OsStr::new("sh")),
        None,
        OsStr::new("/usr/bin:/bin"),
        dir.path(),
    )
    .unwrap();
    assert!(
        [Path::new("/usr/bin/sh"), Path::new("/bin/sh")].contains(&found.as_path()),
        "{}",
        found.display()
    );
}

#[test]
fn a_relative_path_is_relative_to_the_current_directory() {
    let dir = TestDir::new();
    let sac2c = dir.program("sac2c", SCRIPT);
    let sub = dir.dir("sub");
    for (option, variable) in [(Some("../sac2c"), None), (None, Some("../sac2c"))] {
        let found = find_sac2c(
            option.map(OsStr::new),
            variable.map(OsStr::new),
            OsStr::new(""),
            &sub,
        )
        .unwrap();
        assert_eq!(found, sub.join("../sac2c"));
        assert_eq!(
            crate::file_access::metadata(&found).unwrap().len(),
            crate::file_access::metadata(&sac2c).unwrap().len()
        );
    }
    // From another directory, `../sac2c` is another file, which is missing.
    let other = dir.path().join("x/y");
    crate::file_access::create_dir_all(&other).unwrap();
    let error = find_sac2c(Some(OsStr::new("../sac2c")), None, OsStr::new(""), &other).unwrap_err();
    assert!(matches!(error, Sac2cError::NotFound { .. }), "{error:?}");
}

#[test]
fn a_relative_part_of_path_is_relative_to_the_current_directory() {
    let dir = TestDir::new();
    dir.program("sac2c", SCRIPT);
    let sub = dir.dir("sub");
    let found = find_sac2c(None, None, OsStr::new(".."), &sub).unwrap();
    assert_eq!(found, sub.join("../sac2c"));
}

#[test]
fn without_sac2c_in_path_the_error_says_how_to_give_it() {
    let dir = TestDir::new();
    let error = find_sac2c(None, None, os(dir.path()), dir.path()).unwrap_err();
    assert!(matches!(error, Sac2cError::NotInPath), "{error:?}");
    assert_eq!(error.to_string(), "sac2c not found in PATH");
    assert_eq!(
        error.details(),
        ["Give its location with --sac2c <path> or KNAPSAC_SAC2C."]
    );
}

#[test]
fn a_missing_given_path_is_named_with_its_origin() {
    let dir = TestDir::new();
    let missing = dir.join("sac2c");
    let error = find_sac2c(None, Some(os(&missing)), os(dir.path()), dir.path()).unwrap_err();
    assert!(
        matches!(&error, Sac2cError::NotFound { value, origin: Sac2cOrigin::Variable } if value == os(&missing)),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        format!(
            "sac2c not found: {} (from KNAPSAC_SAC2C)",
            missing.display()
        )
    );
    assert!(error.details().is_empty());
}

#[test]
fn a_given_name_that_is_not_in_path_is_named_with_its_origin() {
    let dir = TestDir::new();
    let error = find_sac2c(
        Some(OsStr::new("sac2c_d")),
        None,
        os(dir.path()),
        dir.path(),
    )
    .unwrap_err();
    assert!(
        matches!(
            &error,
            Sac2cError::NotFound {
                origin: Sac2cOrigin::Option,
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "sac2c not found in PATH: sac2c_d (from --sac2c)"
    );
}

#[test]
fn a_file_that_cannot_be_run_is_not_found() {
    let dir = TestDir::new();
    let file = dir.file("sac2c", SCRIPT);
    let directory = dir.dir("directory");
    for path in [&file, &directory] {
        let error = find_sac2c(Some(os(path)), None, OsStr::new(""), dir.path()).unwrap_err();
        assert!(
            matches!(
                &error,
                Sac2cError::NotFound {
                    origin: Sac2cOrigin::Option,
                    ..
                }
            ),
            "{error:?}"
        );
    }
    // Nor in `PATH`.
    let error = find_sac2c(None, None, os(dir.path()), dir.path()).unwrap_err();
    assert!(matches!(error, Sac2cError::NotInPath), "{error:?}");
}

#[test]
fn a_target_has_letters_digits_and_underscores_and_at_most_64_characters() {
    for name in ["seq", "mt_pth", "default_sbi", "9x", &"a".repeat(64)] {
        assert_eq!(Target::new(name).unwrap().as_str(), name);
    }
    for name in ["", "../x", "a/b", "a-b", "a b", "é", &"a".repeat(65)] {
        let error = Target::new(name).unwrap_err();
        assert!(
            matches!(&error, Sac2cError::InvalidTarget { name: given } if given == name),
            "{error:?}"
        );
    }
    assert_eq!(
        Target::new("../x").unwrap_err().to_string(),
        "`../x` is not a valid target: a target's name consists of ASCII letters, digits and `_`, and is at most 64 characters long"
    );
}

fn seq() -> Target {
    Target::new("seq").unwrap()
}

fn module(name: &str) -> ModuleName {
    ModuleName::new(name).unwrap()
}

/// Creates the empty files `names` in `<dir>/tree/host/seq/`, and returns
/// that directory.
fn trees(dir: &Path, names: &[&str]) -> PathBuf {
    let trees = dir.join("tree/host/seq");
    file_access::create_dir_all(&trees).unwrap();
    for name in names {
        file_access::write(&trees.join(name), "").unwrap();
    }
    trees
}

/// The settings of a stand-in for `sac2c` with the target `host/seq`, no
/// variant, `.so`, and `tree_output_dir` and `tree_path`.
fn settings<'a>(tree_output_dir: &'a str, tree_path: &'a str) -> Vec<(&'a str, &'a str)> {
    vec![
        ("TREE_OUTPUTDIR", tree_output_dir),
        ("TREEPATH", tree_path),
        ("TARGET_ENV", "host"),
        ("SBI", "seq"),
        ("VARIANT", ""),
        ("TREE_DLLEXT", ".so"),
    ]
}

/// Replaces the setting `name` in `settings` with `value`.
fn with<'a>(
    mut settings: Vec<(&'a str, &'a str)>,
    name: &str,
    value: &'a str,
) -> Vec<(&'a str, &'a str)> {
    for setting in &mut settings {
        if setting.0 == name {
            setting.1 = value;
        }
    }
    settings
}

/// The modules that the stand-in for `sac2c` with `settings` finds, with
/// `SAC_TREE_PATH` set to `sac_tree_path`.
fn found(
    dir: &TestDir,
    settings: &[(&str, &str)],
    sac_tree_path: Option<&str>,
) -> Result<FoundModules, Sac2cError> {
    let sac2c = Sac2c::new(dir.sac2c(settings), sac_tree_path.map(OsString::from));
    sac2c.found_modules(&seq(), &dir.join("work"), &no_output())
}

/// The path of the tree that `found` gives for the module `name`.
fn tree_of(found: &FoundModules, name: &str) -> Option<PathBuf> {
    match found.find(&module(name)) {
        Some(FoundModule::Tree(tree)) => Some(tree.path.clone()),
        Some(FoundModule::Own(own)) => panic!("{name} is the compiler's own {own}"),
        None => None,
    }
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn the_trees_of_tree_outputdir_sac_tree_path_and_treepath_are_found_in_search_order() {
    let dir = TestDir::new();
    let (output_dir, variable, tree_path) = (dir.dir("out"), dir.dir("var"), dir.dir("path"));
    let output_trees = trees(&output_dir, &["libsacpreludeTree.so", "libStdIOTree.so"]);
    // `TREE_OUTPUTDIR` is a list, as `sac2crc` files add to it with `+=`.
    let second_output = dir.dir("out2");
    let second_output_trees = trees(&second_output, &["libStdIOTree.so", "libFftTree.so"]);
    let output_dirs = format!("{}:{}", text(&output_dir), text(&second_output));
    let variable_trees = trees(&variable, &["libStdIOTree.so", "libFftTree.so"]);
    let path_trees = trees(
        &tree_path,
        &[
            "libFftTree.so",
            "libArrayTree.so",
            "libArrayMod.so",
            "README",
            "lib-xTree.so",
        ],
    );
    let found = found(
        &dir,
        &settings(&output_dirs, text(&tree_path)),
        Some(text(&variable)),
    )
    .unwrap();
    let paths: Vec<PathBuf> = found.trees.iter().map(|tree| tree.path.clone()).collect();
    assert_eq!(
        paths,
        [
            output_trees.join("libStdIOTree.so"),
            output_trees.join("libsacpreludeTree.so"),
            second_output_trees.join("libFftTree.so"),
            second_output_trees.join("libStdIOTree.so"),
            variable_trees.join("libFftTree.so"),
            variable_trees.join("libStdIOTree.so"),
            path_trees.join("libArrayTree.so"),
            path_trees.join("libFftTree.so"),
        ]
    );
    assert_eq!(
        tree_of(&found, "StdIO"),
        Some(output_trees.join("libStdIOTree.so"))
    );
    assert_eq!(
        tree_of(&found, "Fft"),
        Some(second_output_trees.join("libFftTree.so"))
    );
    assert_eq!(tree_of(&found, "Matrix"), None);
    // The size and time of change, for the build identity.
    let tree = &found.trees[0];
    let metadata = file_access::metadata(&tree.path).unwrap();
    assert_eq!(tree.size, 0);
    assert_eq!(tree.modified, metadata.modified().unwrap());
}

#[test]
fn a_tree_with_the_variant_comes_before_one_without_it() {
    let dir = TestDir::new();
    let (first, second) = (dir.dir("first"), dir.dir("second"));
    let first_trees = trees(&first, &["libArrayTree.so", "libStdIOTree.so"]);
    let second_trees = trees(&second, &["libArrayTree-checks.so"]);
    let tree_path = format!("{}:{}", text(&first), text(&second));
    let settings = with(settings("", &tree_path), "VARIANT", "-checks");
    let found = found(&dir, &settings, None).unwrap();
    assert_eq!(
        tree_of(&found, "Array"),
        Some(second_trees.join("libArrayTree-checks.so"))
    );
    // Without the variant, `sac2c` falls back to the tree without it.
    assert_eq!(
        tree_of(&found, "StdIO"),
        Some(first_trees.join("libStdIOTree.so"))
    );
    let variants: Vec<(String, bool)> = found
        .trees
        .iter()
        .map(|tree| (tree.module.to_string(), tree.has_variant))
        .collect();
    assert_eq!(
        variants,
        [
            ("Array".to_string(), false),
            ("StdIO".to_string(), false),
            ("Array".to_string(), true)
        ]
    );
}

#[test]
fn another_extension_than_so_is_used() {
    let dir = TestDir::new();
    let path = dir.dir("path");
    let trees = trees(&path, &["libArrayTree.dylib", "libStdIOTree.so"]);
    let settings = with(settings("", text(&path)), "TREE_DLLEXT", ".dylib");
    let found = found(&dir, &settings, None).unwrap();
    assert_eq!(
        tree_of(&found, "Array"),
        Some(trees.join("libArrayTree.dylib"))
    );
    assert_eq!(tree_of(&found, "StdIO"), None);
}

#[test]
fn names_are_compared_without_case_with_the_same_case_first() {
    let dir = TestDir::new();
    let (first, second) = (dir.dir("first"), dir.dir("second"));
    let first_trees = trees(&first, &["libArrayTree.so"]);
    let second_trees = trees(&second, &["libarrayTree.so"]);
    let tree_path = format!("{}:{}", text(&first), text(&second));
    let found = found(&dir, &settings("", &tree_path), None).unwrap();
    assert_eq!(
        tree_of(&found, "ARRAY"),
        Some(first_trees.join("libArrayTree.so"))
    );
    assert_eq!(
        tree_of(&found, "array"),
        Some(second_trees.join("libarrayTree.so"))
    );
}

#[test]
fn the_compilers_own_modules_are_found_without_a_tree() {
    let dir = TestDir::new();
    let found = found(&dir, &settings("", ""), None).unwrap();
    assert!(found.trees.is_empty());
    for (name, own) in [
        ("SacPrelude", "sacprelude"),
        ("rterror", "rterror"),
        ("sacprelude_d", "sacprelude_d"),
        ("RTerror_d", "rterror_d"),
    ] {
        assert_eq!(found.find(&module(name)), Some(FoundModule::Own(own)));
    }
    assert_eq!(found.find(&module("sacprelude_x")), None);
}

/// A relative path from the current directory to `path`, through `/`, which
/// would find `path` if it were followed.
fn relative_to_current_dir(path: &Path) -> String {
    let current = std::env::current_dir().unwrap();
    let ups = current
        .components()
        .filter(|component| matches!(component, Component::Normal(_)))
        .count();
    let mut relative = "../".repeat(ups);
    relative.push_str(text(path).trim_start_matches('/'));
    relative
}

#[test]
fn missing_directories_and_empty_and_relative_entries_are_skipped() {
    let dir = TestDir::new();
    let (path, relative) = (dir.dir("path"), dir.dir("relative"));
    let path_trees = trees(&path, &["libArrayTree.so"]);
    trees(&relative, &["libRelativeTree.so"]);
    let relative = relative_to_current_dir(&relative);
    // Followed from here, the relative entry would find the tree.
    let followed = Path::new(&relative).join("tree/host/seq/libRelativeTree.so");
    assert!(file_access::exists(&followed).unwrap());
    let missing = dir.join("missing");
    let no_tree = dir.dir("no-tree");
    let file = dir.file("file", "");
    let tree_path = format!(
        ":{relative}::{}:{}:{}:{}:",
        text(&missing),
        text(&no_tree),
        text(&file),
        text(&path)
    );
    let variable = format!("{relative}:{}:", text(&missing));
    let found = found(&dir, &settings(&relative, &tree_path), Some(&variable)).unwrap();
    let paths: Vec<PathBuf> = found.trees.iter().map(|tree| tree.path.clone()).collect();
    assert_eq!(paths, [path_trees.join("libArrayTree.so")]);
}

#[test]
fn a_setting_that_cannot_be_part_of_a_path_is_refused() {
    for (name, value) in [
        ("SBI", "../seq"),
        ("TARGET_ENV", "a/b"),
        ("TARGET_ENV", ".."),
        ("TARGET_ENV", ""),
        ("SBI", ""),
        ("TREE_DLLEXT", ""),
        ("TREE_DLLEXT", "/.so"),
        ("VARIANT", ".."),
        ("VARIANT", "-a/b"),
    ] {
        let dir = TestDir::new();
        let settings = with(settings("", ""), name, value);
        let error = found(&dir, &settings, None).unwrap_err();
        assert!(
            matches!(&error, Sac2cError::Setting { value: given, .. } if given == value),
            "{name} {value}: {error:?}"
        );
        assert_eq!(
            error.to_string(),
            format!("sac2c -t seq -C {name} gives {value:?}, which cannot be part of a path")
        );
    }
    assert_eq!(
        Sac2cError::Setting {
            command: "sac2c -t seq -C SBI".to_string(),
            value: "../seq".to_string()
        }
        .to_string(),
        "sac2c -t seq -C SBI gives \"../seq\", which cannot be part of a path"
    );
    // An empty variant is no variant.
    let dir = TestDir::new();
    assert!(found(&dir, &settings("", ""), None).is_ok());
}

#[test]
fn a_setting_with_a_line_break_or_another_control_character_is_refused() {
    for value in ["seq\nmt_pth", "seq\r", "a\tb", "seq\n"] {
        let dir = TestDir::new();
        let work = dir.join("work");
        let sac2c = Sac2c::new(dir.sac2c(&with(settings("", ""), "SBI", value)), None);
        let error = sac2c
            .setting(&seq(), "SBI", &work, &no_output())
            .unwrap_err();
        assert!(
            matches!(&error, Sac2cError::ControlCharacter { value: given, .. } if given == value),
            "{value:?}: {error:?}"
        );
        assert!(!file_access::exists(&work).unwrap());
    }
    let dir = TestDir::new();
    let sac2c = Sac2c::new(
        dir.sac2c(&with(settings("", ""), "SBI", "seq\nmt_pth")),
        None,
    );
    let error = sac2c
        .found_modules(&seq(), &dir.join("work"), &no_output())
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "sac2c -t seq -C SBI gives \"seq\\nmt_pth\", which contains a line break or another control character"
    );
    assert!(error.details().is_empty());
}

#[test]
fn each_call_runs_in_an_empty_directory_that_is_removed_afterwards() {
    let dir = TestDir::new();
    let work = dir.join("work");
    // A leftover of an interrupted run.
    file_access::create_dir(&work).unwrap();
    file_access::write(&work.join("tree"), "").unwrap();
    let sac2c = Sac2c::new(dir.sac2c(&settings("", "")), Some(OsString::from("/x:y")));
    let value = sac2c.setting(&seq(), "SBI", &work, &no_output()).unwrap();
    assert_eq!(value, "seq");
    assert!(!file_access::exists(&work).unwrap());
    let log = file_access::read_to_string(&dir.join("sac2c.log")).unwrap();
    assert_eq!(log, format!("{}\nSAC_TREE_PATH=/x:y\n", text(&work)));

    // Every call of `found_modules`, also without `SAC_TREE_PATH`.
    let without = Sac2c::new(sac2c.path().to_path_buf(), None);
    file_access::remove_file(&dir.join("sac2c.log")).unwrap();
    without.found_modules(&seq(), &work, &no_output()).unwrap();
    assert!(!file_access::exists(&work).unwrap());
    let log = file_access::read_to_string(&dir.join("sac2c.log")).unwrap();
    let call = format!("{}\nSAC_TREE_PATH unset\n", text(&work));
    assert_eq!(log, call.repeat(6));
}

#[test]
fn a_failed_call_gives_its_output_and_still_removes_the_directory() {
    let dir = TestDir::new();
    let work = dir.join("work");
    let sac2c = Sac2c::new(dir.sac2c(&[]), None);
    let error = sac2c
        .setting(&seq(), "SBI", &work, &no_output())
        .unwrap_err();
    assert!(matches!(error, Sac2cError::Failed { .. }), "{error:?}");
    assert_eq!(
        error.to_string(),
        "`sac2c -t seq -C SBI` failed with exit code 1"
    );
    assert_eq!(error.details(), ["unknown setting SBI"]);
    assert!(!file_access::exists(&work).unwrap());
}

#[test]
fn a_sac2c_that_cannot_be_started_is_an_error() {
    let dir = TestDir::new();
    let work = dir.join("work");
    let sac2c = Sac2c::new(dir.join("missing"), None);
    let error = sac2c
        .setting(&seq(), "SBI", &work, &no_output())
        .unwrap_err();
    assert!(matches!(error, Sac2cError::Start { .. }), "{error:?}");
    assert_eq!(error.to_string(), "cannot run `sac2c -t seq -C SBI`");
    assert!(!file_access::exists(&work).unwrap());
}

/// Uses the installed `sac2c`, from `KNAPSAC_SAC2C` or `PATH`, if there is
/// one. Its configuration and standard library are outside the test
/// directory, which `sac2c` and the listing of trees may read.
#[test]
fn the_real_sac2c_finds_its_own_modules() {
    let dir = TestDir::new();
    let variable = std::env::var_os("KNAPSAC_SAC2C");
    let search_path = std::env::var_os("PATH").unwrap_or_default();
    let Ok(path) = find_sac2c(None, variable.as_deref(), &search_path, dir.path()) else {
        eprintln!(
            "skipped: sac2c is not installed (neither KNAPSAC_SAC2C nor PATH gives one), so the test with the real sac2c does not run"
        );
        return;
    };
    let sac2c = Sac2c::new(path, std::env::var_os("SAC_TREE_PATH"));
    let found = sac2c
        .found_modules(&seq(), &dir.join("work"), &no_output())
        .unwrap();
    let prelude = ["sacprelude", "sacprelude_d"].into_iter().find_map(|name| {
        match found.find(&module(name)) {
            Some(FoundModule::Tree(tree)) => Some(tree.path.clone()),
            _ => None,
        }
    });
    assert!(
        prelude.is_some(),
        "sac2c's prelude is not among the trees found: {:?}",
        found.trees
    );
}
