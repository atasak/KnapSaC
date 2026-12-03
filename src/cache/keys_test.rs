use crate::cache::keys::*;
use crate::manifest::git_url::GitUrl;
use crate::manifest::identifiers::PackageName;

fn url(text: &str) -> GitUrl {
    GitUrl::new(text).unwrap()
}

fn repo_key(text: &str) -> String {
    RepoKey::new(&url(text)).as_str().to_string()
}

fn hash(normalized: &str) -> String {
    ShortHash::of(normalized.as_bytes()).as_str().to_string()
}

#[test]
fn the_short_hash_is_16_lowercase_hexadecimal_digits() {
    let digits = ShortHash::of(b"https://gitlab.com/sac/numerics");
    assert_eq!(digits.as_str().len(), 16);
    assert!(
        digits
            .as_str()
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    );
    // The first 8 bytes of the SHA-256 of "abc".
    assert_eq!(ShortHash::of(b"abc").as_str(), "ba7816bf8f01cfea");
}

#[test]
fn the_scheme_and_host_become_lowercase() {
    assert_eq!(
        normalized_url(&url("HTTPS://GitLab.COM/Sac/Numerics")),
        "https://gitlab.com/Sac/Numerics"
    );
    // The user and the port are kept.
    assert_eq!(
        normalized_url(&url("ssh://Me@Host.org:2222/Sac/fft")),
        "ssh://Me@host.org:2222/Sac/fft"
    );
}

#[test]
fn a_trailing_slash_and_dot_git_are_removed() {
    for spelling in [
        "https://gitlab.com/sac/numerics",
        "https://gitlab.com/sac/numerics/",
        "https://gitlab.com/sac/numerics.git",
        "https://gitlab.com/sac/numerics.git/",
        "https://GitLab.com/sac/numerics.git/",
    ] {
        assert_eq!(
            normalized_url(&url(spelling)),
            "https://gitlab.com/sac/numerics",
            "{spelling}"
        );
    }
}

#[test]
fn two_spellings_of_one_url_give_the_same_key() {
    assert_eq!(
        repo_key("https://GitLab.com/sac/numerics.git/"),
        repo_key("https://gitlab.com/sac/numerics")
    );
    assert_eq!(
        repo_key("https://gitlab.com/sac/numerics"),
        format!("numerics-{}", hash("https://gitlab.com/sac/numerics"))
    );
}

#[test]
fn an_scp_like_url_keeps_its_form() {
    assert_eq!(
        normalized_url(&url("git@GitHub.com:sac/fft.git")),
        "git@github.com:sac/fft"
    );
    assert_eq!(
        normalized_url(&url("Me@[::1]:sac/fft/")),
        "Me@[::1]:sac/fft"
    );
    assert_eq!(normalized_url(&url("Host:fft.git")), "host:fft");
}

#[test]
fn two_spellings_of_an_scp_like_url_give_the_same_key() {
    let key = repo_key("git@github.com:sac/fft");
    assert_eq!(repo_key("git@GitHub.com:sac/fft.git"), key);
    assert_eq!(repo_key("git@github.com:sac/fft/"), key);
    assert_eq!(key, format!("fft-{}", hash("git@github.com:sac/fft")));
    // The readable part is the last part after the `:`.
    assert_eq!(repo_key("host:fft"), format!("fft-{}", hash("host:fft")));
}

#[test]
fn an_scp_like_url_and_its_ssh_url_give_different_keys() {
    let scp = repo_key("git@github.com:sac/fft.git");
    let ssh = repo_key("ssh://git@github.com/sac/fft.git");
    assert_ne!(scp, ssh);
    assert_eq!(ssh, format!("fft-{}", hash("ssh://git@github.com/sac/fft")));
}

#[test]
fn https_and_ssh_urls_give_different_keys() {
    assert_ne!(
        repo_key("https://github.com/sac/fft"),
        repo_key("ssh://git@github.com/sac/fft")
    );
}

#[test]
fn a_path_keeps_its_case_and_is_not_resolved() {
    assert_eq!(
        normalized_url(&url("/Home/Me/../FFT.git/")),
        "/Home/Me/../FFT"
    );
    assert_eq!(
        repo_key("/Home/Me/FFT"),
        format!("fft-{}", hash("/Home/Me/FFT"))
    );
    assert_ne!(repo_key("/home/me/fft"), repo_key("/Home/Me/FFT"));
    assert_eq!(
        normalized_url(&url("file:///Home/Me/FFT.git")),
        "file:///Home/Me/FFT"
    );
}

#[test]
fn the_readable_part_has_only_lowercase_letters_digits_dashes_and_underscores() {
    assert_eq!(
        repo_key("https://h.org/a/My.Lib+2_x-y"),
        format!("my_lib_2_x-y-{}", hash("https://h.org/a/My.Lib+2_x-y"))
    );
    // A letter that is not ASCII also becomes `_`, once for each character.
    assert_eq!(
        repo_key("/srv/Zürich"),
        format!("z_rich-{}", hash("/srv/Zürich"))
    );
}

#[test]
fn a_url_without_a_path_has_an_empty_readable_part() {
    assert_eq!(
        repo_key("https://Example.org/"),
        format!("-{}", hash("https://example.org"))
    );
}

#[test]
fn the_package_key_is_the_name_and_the_hash_of_the_normalized_url() {
    let name = PackageName::new("blas").unwrap();
    let key = PackageKey::new(&name, &url("https://GitLab.com/sac/numerics.git"));
    assert_eq!(
        key.as_str(),
        format!("blas-{}", hash("https://gitlab.com/sac/numerics"))
    );
    assert_eq!(
        key,
        PackageKey::new(&name, &url("https://gitlab.com/sac/numerics/"))
    );
    // The repository key of the same URL has the same hash.
    let repo = RepoKey::new(&url("https://gitlab.com/sac/numerics"));
    assert!(repo.as_str().ends_with(&key.as_str()["blas".len()..]));
}
