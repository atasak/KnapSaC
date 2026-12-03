use proptest::prelude::*;

use crate::manifest::identifiers::{
    Commit, ExecutableName, IdentifierError, ModuleName, PackageName, ProfileName, RefName,
};

#[test]
fn names_follow_the_general_rules() {
    for good in [
        "m",
        "matrix",
        "my-matrix",
        "my_matrix2",
        "a-",
        &"m".repeat(64),
    ] {
        assert_eq!(PackageName::new(good).unwrap().as_str(), good);
        assert_eq!(ExecutableName::new(good).unwrap().as_str(), good);
        assert_eq!(ProfileName::new(good).unwrap().as_str(), good);
    }
    for bad in [
        "",
        "Matrix",
        "2d",
        "-m",
        "_m",
        "m.x",
        "m x",
        "mätrix",
        &"m".repeat(65),
    ] {
        let error = IdentifierError::Name(bad.to_string());
        assert_eq!(PackageName::new(bad), Err(error.clone()), "{bad}");
        assert_eq!(ExecutableName::new(bad), Err(error.clone()), "{bad}");
        assert_eq!(ProfileName::new(bad), Err(error), "{bad}");
    }
}

#[test]
fn exec_is_not_a_package_name_but_an_executable_may_be_called_exec() {
    assert_eq!(PackageName::new("exec"), Err(IdentifierError::Exec));
    assert_eq!(ExecutableName::new("exec").unwrap().as_str(), "exec");
    assert!(PackageName::new("exec2").is_ok());
}

#[test]
fn exec_is_not_a_profile_name_because_profiles_follow_the_rules_for_package_names() {
    let error = ProfileName::new("exec").unwrap_err();
    assert_eq!(error, IdentifierError::ExecProfile);
    assert_eq!(
        error.to_string(),
        "`exec` is not a profile name, because profiles follow the rules for package names"
    );
}

#[test]
fn default_is_not_a_profile_name() {
    assert_eq!(ProfileName::new("default"), Err(IdentifierError::Default));
    assert!(PackageName::new("default").is_ok());
}

#[test]
fn module_names_follow_their_rules() {
    for good in ["Foo", "foo", "Solve", "a_1", "X", &"M".repeat(64)] {
        assert_eq!(ModuleName::new(good).unwrap().as_str(), good);
    }
    for bad in [
        "",
        "1Foo",
        "_Foo",
        "Foo-Bar",
        "Foo.Bar",
        "Fö",
        &"M".repeat(65),
    ] {
        assert_eq!(
            ModuleName::new(bad),
            Err(IdentifierError::Module(bad.to_string())),
            "{bad}"
        );
    }
    assert_eq!(
        ModuleName::new("Foo").unwrap().folded(),
        ModuleName::new("foo").unwrap().folded()
    );
}

#[test]
fn a_commit_is_40_or_64_hexadecimal_digits_in_lowercase() {
    let sha1 = "3147391d946bb4b6c68edd901f2add6ac1f31f8c";
    let sha256 = "ab".repeat(32);
    assert_eq!(Commit::new(sha1).unwrap().as_str(), sha1);
    assert_eq!(Commit::new(&sha256).unwrap().as_str(), sha256);
    assert_eq!(
        Commit::new(&sha1.to_ascii_uppercase()).unwrap().as_str(),
        sha1
    );
    for bad in [
        &sha1[..39],
        &format!("{sha1}a"),
        &format!("{}g", &sha1[..39]),
        "",
        &"a".repeat(63),
    ] {
        assert_eq!(
            Commit::new(bad),
            Err(IdentifierError::Commit(bad.to_string())),
            "{bad}"
        );
    }
}

#[test]
fn ref_names_follow_git_check_ref_format() {
    for good in [
        "main",
        "feature/fast-fft",
        "v1.2.0",
        "a.b",
        "-x",
        "ü",
        "a@b",
        "@x",
    ] {
        assert_eq!(RefName::new(good).unwrap().as_str(), good, "{good}");
    }
    let bad = [
        "",
        "@",
        "a..b",
        "x:y",
        "/main",
        "main/",
        "a//b",
        ".hidden",
        "a/.hidden",
        "main.lock",
        "a.lock/b",
        "main.",
        "a@{1}",
        "a b",
        "a~1",
        "a^",
        "a?",
        "a*",
        "a[b",
        "a\\b",
        "a\tb",
        "a\u{7f}",
    ];
    for name in bad {
        assert!(
            matches!(RefName::new(name), Err(IdentifierError::RefName { name: error, .. }) if error == name),
            "{name:?}"
        );
    }
}

#[test]
fn identifiers_read_from_text_and_show_as_text() {
    let name: PackageName = "matrix".parse().unwrap();
    assert_eq!(name.to_string(), "matrix");
    assert!("Matrix".parse::<PackageName>().is_err());
    let module: ModuleName = "Solve".parse().unwrap();
    assert_eq!(module.as_ref(), "Solve");
}

#[test]
fn the_errors_explain_the_rules() {
    assert_eq!(
        IdentifierError::Name("Matrix".into()).to_string(),
        "`Matrix` is not a valid name: a name consists of lowercase ASCII letters, digits, `-` and `_`, starts with a letter and is at most 64 characters long"
    );
    assert_eq!(
        RefName::new("a..b").unwrap_err().to_string(),
        "`a..b` is not a valid Git ref name: it contains `..`"
    );
}

proptest! {
    #![proptest_config(crate::testing::proptest_config::config())]

    #[test]
    fn checking_any_identifier_never_panics(text in ".*") {
        let _ = PackageName::new(&text);
        let _ = ExecutableName::new(&text);
        let _ = ProfileName::new(&text);
        let _ = ModuleName::new(&text);
        let _ = Commit::new(&text);
        let _ = RefName::new(&text);
    }

    #[test]
    fn a_valid_name_is_kept_as_it_is(name in "[a-z][a-z0-9_-]{0,63}") {
        prop_assume!(name != "exec");
        let package = PackageName::new(&name).unwrap();
        prop_assert_eq!(package.as_str(), name.as_str());
    }
}
