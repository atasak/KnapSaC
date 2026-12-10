# The package index

The package index is one file on the SaC website. It only lists packages and the
locations of their Git repositories. Versions come from the Git tags, and the
code stays in Git. KnapSaC downloads the file and keeps a copy in the
[central cache](central-cache.md). Dependencies directly from Git or from a path
keep working without the index.

## The file

The index is a TOML file, `index.toml`:

```toml
version = 1

[packages]
fft = { git = "https://gitlab.com/sac/fft.git" }
blas = { git = "https://gitlab.com/sac/numerics.git" }
lapack = { git = "https://gitlab.com/sac/numerics.git" }
```

- **`version`** is the format of the file.
- **Each key in `[packages]` is a package's name**, with the rules for names in
  [the configuration file](configuration-file.md#general-rules). Its `git` is the URL
  of the package's Git repository.
- **Each entry gives only the name and the repository.** One repository can
  hold several packages, such as `blas` and `lapack` above. The root
  `KnapSaC.toml` of each commit says where they are (see
  [the configuration file](configuration-file.md#packages)), so a package can
  move between versions. The `name` in the package's own `KnapSaC.toml` must
  equal its name in the index, as for every dependency.
- **Every version of KnapSaC reads the same file**, so a change to it must not
  break older versions. KnapSaC therefore ignores fields that it does not know,
  in the file and in each entry, so that fields can be added later. `version`
  only changes for a change that older versions cannot handle. A file with
  another `version`, or that cannot be read, is an error that says that the
  index needs a newer version of KnapSaC, or that it is invalid. The file
  cannot be read when it is not TOML, or when `version` or `[packages]` is
  missing or has the wrong type.
- **An invalid entry is skipped**, such as one with a name that breaks the
  rules, like `exec`, or without a `git` that is a string. It is only an error
  when a dependency asks for that name:

  ```text
  error: the index entry for fft is invalid: it has no `git`
  ```

  A later version of KnapSaC may allow names or sources that this one does
  not, and such an entry must not break the whole index for older versions.
- **An index read from a URL names only remote repositories:** a `git` with
  `https`, `ssh` or `git`, or an scp-like URL (see
  [the central cache](central-cache.md#urls)). A `file://` URL or a path
  there would make KnapSaC read a repository on the user's own machine that
  the index's maintainers chose. Such an entry is invalid, so it is skipped
  as above, and only an error when a dependency asks for its name:

  ```text
  error: the index entry for fft is invalid: an index from a URL names only remote repositories, not /srv/git/fft
  ```

  An index read from a file, with `KNAPSAC_INDEX` (see
  [its location](#its-location)), may also name local repositories, which the
  tests of the program use.

## Its location

The index is at `https://www.sac-home.org/knapsac/index.toml`.

- **The URL is defined in one place in the code**, so that it can easily be
  changed.
- **The environment variable `KNAPSAC_INDEX`** gives another location: a URL
  with `https`, or an absolute path to a file. A relative path is an error. A
  file is read directly, and `<cache>/index/` is neither read nor written.
- **Without the feature
  [`real-directories`](file-access.md#the-feature-real-directories)**, which
  includes every build with `debug_assertions`, there is no default.
  `KNAPSAC_INDEX` must then be an absolute path to a file inside a
  [test directory](file-access.md#the-test-directories). A missing
  `KNAPSAC_INDEX` and a URL are errors, which say that this build only reads a
  local index, and that a build for real use needs `real-directories`. Both are
  only reported when a command [needs the index](#downloading-it), so commands
  that do not need it work without `KNAPSAC_INDEX`. A development build
  therefore never contacts the SaC website.
- **The library takes the location from its caller.** Only the program looks at
  `KNAPSAC_INDEX` and the default.
- **The library also takes the download from its caller**, as an implementation
  of a trait with one method. It gets the URL and the `ETag` of the copy, if
  there is one, and returns one of three results: the file has not changed;
  the new file, with its `ETag` if the server sent one; or an error that says
  why the server could not be reached or what it answered. The program passes
  the real HTTPS client. That client is always compiled, so the checks cover
  it, but without `real-directories` it refuses to run and returns an error.
- **Tests use a fake of the download**, in `knapsac::testing`, which only exists
  without the feature (see the [conventions](../dev/conventions.md#the-crate)).
  Each test gives it the responses in order, and it records each request with
  its `If-None-Match`. Everything under [downloading it](#downloading-it) is
  therefore tested without the network. Tests of the program in `tests/`
  cannot use the fake, and give `KNAPSAC_INDEX` as a file in their test
  directory, whose entries name remotes there with `file://` URLs.
- **Not chosen:** a fake index built into development builds as their default.
  Its entries could not name remotes in a test directory, so tests could not
  use it.

## Downloading it

KnapSaC reads the index only when a command needs it, which is when it

- [chooses versions](versions-and-lock-file.md#choosing-versions) for a package
  from the index, or
- contacts the remote of a package from the index, to list its tags or to
  download a version that is not in the cache.

A build whose lock file fits and whose versions are all in the cache therefore
never reads the index.

- **It is downloaded at most once per command**, the first time that the
  command needs it. KnapSaC keeps the parsed index in memory for later uses in
  the same command.
- **The request is conditional.** KnapSaC keeps the copy in
  `<cache>/index/index.toml`, the URL that it came from in `<cache>/index/url`,
  and the `ETag` that the server sent with it in `<cache>/index/etag`. It sends
  the `ETag` with `If-None-Match`, so an unchanged file is not downloaded again.
  On a `304`, it touches the copy, so that its age is the time since the last
  check.
- **The copy only counts for its own URL.** If `url` is missing or holds
  another URL than the one that the command uses, KnapSaC treats the cache as
  having no copy: it sends no `ETag`, does not fall back to the copy, and
  replaces it with the new download. Otherwise, with `KNAPSAC_INDEX` set to a
  mirror, the copy of the default index would be used as a fallback for the
  mirror, and its `ETag` sent to it.
- **Without the network**, or if the server gives an error, KnapSaC uses the copy
  and prints a warning that says how old it is. Without a copy, it stops with an
  error that names the URL and the reason.
- **The copy is replaced as a whole.** KnapSaC takes the lock
  `<cache>/locks/index.lock` before it reads `url` and `etag`, and holds it
  while it downloads. When it has to wait for the lock, it prints once
  `Waiting for another KnapSaC process that downloads the package index`, as
  for the [other locks](central-cache.md#using-the-cache-at-the-same-time).
  It writes the new file to `tmp/` and renames it over the
  copy. Another process therefore reads either the old copy or the new one, and
  never sends an `ETag` that belongs to another copy.
- **The copy is written first, then `url`, then its `ETag`**, each in the same
  way, through `tmp/`. If KnapSaC is interrupted after the copy, the new copy
  has the old `url` or the old `ETag`, and the next request downloads the file
  again. The other order could leave the old copy with the new `ETag`, which
  the server would then never replace. When the URL has changed, KnapSaC
  removes `url` and `etag` before it writes the copy. If it is then
  interrupted, the cache has a copy without `url`, which counts as no copy.
  Otherwise the copy of the new URL would have the old `url`, and be used as
  the fallback for the old URL, with an `ETag` of the old URL sent to the new
  one. If the server sends no `ETag`, KnapSaC removes `etag` after it writes
  `url`.
- **A downloaded file that cannot be read** does not replace the copy. KnapSaC
  uses the copy with the warning for a server that cannot be reached, which
  also names the reason. Without a copy, it stops with an error.
- **KnapSaC downloads it over HTTPS with a library**, which uses the proxy in
  `HTTPS_PROXY` as other programs do, and checks certificates against the
  system's store. A redirect to `http://` is an error. The
  [conventions](../dev/conventions.md#the-crate) name the crate.
- **A download that takes too long** counts as a server that cannot be
  reached. The limits are `index_connect_timeout` and `index_timeout` in the
  [settings file](building-and-running.md#the-settings-file), and the library
  takes them from its caller.

### A package that is not in the index

```text
error: package fft is not in the package index (https://www.sac-home.org/knapsac/index.toml)
  matrix depends on fft ^0.3
  To use a package from a Git repository, give its URL:
    fft = { git = "https://…", version = "0.3" }
```

## Identity and location

**A package from the index is identified by its name.** Its URL only says where
its repository is now, so a repository can move without changing the package.
The [lock file](versions-and-lock-file.md#the-lock-file) refers to packages by
name, and stores the URL that the index gave.

- **The index decides where a package is.** If it gives another repository
  than the lock file, a URL with another normalized form, KnapSaC uses the new URL, and checks that the locked tag there
  still points to the locked commit. If it does, KnapSaC writes the new URL to
  the lock file and prints:

  ```text
  Moving fft https://gitlab.com/sac/fft.git -> https://github.com/sac/fft.git
  ```

  This needs no consent from the developer, because the code is the same commit.
  If the tag points to another commit, it is the error for a
  [moved tag](versions-and-lock-file.md#a-moved-or-missing-tag). With
  `--locked`, the new URL is an error, like any other change to the lock file,
  which suggests `knapsac update <name>` (see
  [`--locked`](versions-and-lock-file.md#when-the-lock-file-changes)).
- **Another spelling of the same URL is not a move.** KnapSaC compares the
  [normalized URLs](central-cache.md#keys), so a URL that differs only by a
  trailing `.git` or `/`, or the case of its scheme or host, is the same
  repository, with the same entries in the cache. KnapSaC then writes the
  index's spelling to the lock file, without `Moving` and without checking
  the tag again. With `--locked`, it is not an error: KnapSaC uses the lock
  file's spelling and leaves the file as it is.
- **The keys of the cache stay based on the URL** (see
  [the central cache](central-cache.md#keys)). A moved repository is therefore
  downloaded and built again once, and the old entries are removed as they age.
- **Not chosen:** keys in the cache based on the name in the index. It avoids
  that one build, but a package from the index and a Git dependency on the same
  repository would no longer share their entries.

## Adding a package

A package is added to the index by a merge request to the repository of the SaC
website, which its maintainers review. KnapSaC has no command for this.

- **Names are first come, first served.**
- **Entries are never removed**, because that would break every build that uses
  the package. The owner of a package can change its URL.

This process may change later.
