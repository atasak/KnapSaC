use proptest::prelude::*;

use crate::manifest::git_url::{GitUrl, Refusal};

fn refusal(url: &str) -> Refusal {
    let error = GitUrl::new(url).unwrap_err();
    assert_eq!(error.url, url);
    error.reason
}

#[test]
fn allowed_urls_are_kept_as_they_are() {
    for url in [
        "https://gitlab.com/sac/numerics.git",
        "HTTPS://GitLab.com/sac/numerics.git",
        "ssh://git@github.com/sac/fft.git",
        "git://example.org/fft.git",
        "file:///srv/git/fft.git",
        "git@github.com:sac/fft.git",
        "github.com:sac/fft.git",
        "git@[::1]:sac/fft.git",
        "[2001:db8::1]:fft",
        "/home/me/fft",
        "/srv/a::b",
        "https://example.org/a::b",
    ] {
        assert_eq!(GitUrl::new(url).unwrap().as_str(), url, "{url}");
    }
}

#[test]
fn a_url_that_starts_with_a_dash_is_refused() {
    assert_eq!(refusal("-upload-pack=touch"), Refusal::StartsWithDash);
    assert_eq!(refusal("--help"), Refusal::StartsWithDash);
}

#[test]
fn a_transport_with_a_helper_is_refused() {
    assert_eq!(
        refusal("ext::sh -c touch% /tmp/x"),
        Refusal::Transport("ext".into())
    );
    assert_eq!(refusal("fd::17"), Refusal::Transport("fd".into()));
    assert_eq!(
        refusal("https::https://example.org/x"),
        Refusal::Transport("https".into())
    );
}

#[test]
fn only_four_schemes_are_allowed() {
    for (url, scheme) in [
        ("http://gitlab.com/sac/fft.git", "http"),
        ("ftp://example.org/fft.git", "ftp"),
        ("git+ssh://example.org/fft.git", "git+ssh"),
    ] {
        assert_eq!(refusal(url), Refusal::Scheme(scheme.into()), "{url}");
    }
}

#[test]
fn an_scp_like_url_whose_user_or_host_starts_with_a_dash_is_refused() {
    assert_eq!(refusal("git@-oProxyCommand=x:fft"), Refusal::ScpDash);
    assert_eq!(refusal("-oProxyCommand=x:fft"), Refusal::StartsWithDash);
    assert_eq!(refusal("-x@host:fft"), Refusal::StartsWithDash);
    assert_eq!(refusal("a@-host:fft"), Refusal::ScpDash);
}

#[test]
fn an_scp_like_url_with_an_invalid_host_is_refused() {
    for (url, host) in [
        ("git@:fft", ""),
        ("git@ho_st:fft", "ho_st"),
        ("git@h st:fft", "h st"),
        ("[]:fft", "[]"),
        ("[::1:fft", "[::1:fft"),
        ("[::1]x:fft", "[::1]x:fft"),
        ("[::g]:fft", "[::g]"),
    ] {
        assert_eq!(refusal(url), Refusal::ScpHost(host.into()), "{url}");
    }
}

#[test]
fn a_relative_path_is_refused() {
    for url in ["../fft", "fft", "./fft", "", "a/b:c"] {
        assert_eq!(refusal(url), Refusal::RelativePath, "{url}");
    }
}

#[test]
fn the_error_names_the_url_and_the_reason() {
    let error = GitUrl::new("http://example.org/x").unwrap_err();
    assert_eq!(
        error.to_string(),
        "the URL `http://example.org/x` is refused"
    );
    assert_eq!(
        std::error::Error::source(&error).unwrap().to_string(),
        "its scheme `http` is not one of `https`, `ssh`, `git` and `file`"
    );
}

proptest! {
    #![proptest_config(crate::testing::proptest_config::config())]

    #[test]
    fn checking_any_url_never_panics(url in ".*") {
        let _ = GitUrl::new(&url);
    }

    #[test]
    fn a_url_that_starts_with_a_dash_is_always_refused(rest in ".*") {
        let url = format!("-{rest}");
        prop_assert_eq!(refusal(&url), Refusal::StartsWithDash);
    }
}
