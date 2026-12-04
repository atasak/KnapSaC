# Phase 16: the package index

This phase lets dependencies refer to packages by name, through the
[package index](../../design/package-index.md) on the SaC website. [Phase 10](../done/phase-10.md) designs it, except for the choice
of the HTTPS client, which 16D1 makes. Tests never use the real index or the
network: they give the library a local file, or a fake of the download (10D14).

- [x] **Design steps** (*Steps and phases* in doc/dev/claude.md).

- [x] 16D1: **The HTTPS client** (10D7, 3D8). Choose the crate that downloads
  the index, with the behaviour that the
  [design](../../design/package-index.md) asks for, such as conditional
  requests, proxies and TLS, and record the choice in the
  [conventions](../conventions.md). *Done when:* the conventions name the
  crate and why, and 16I1 matches it.

- [ ] **Design check** (*Procedures* in doc/dev/claude.md).

- [ ] 16I1: **Reading the index** (10D7, 3D11, 16D1; after 13I1). Read the index from the
  location that the caller gives: a URL with `https`, or a file. Download it at
  most once per command with a conditional request, keep the copy and its `ETag`
  in `<cache>/index/` under its lock, the copy before the `ETag`, and fall back
  to the copy with a warning, also when a download cannot be read.
  Ignore unknown fields. Put the download behind the trait that the
  [design](../../design/package-index.md#its-location) describes, with the real
  HTTPS client of 16D1 (`ureq` as the
  [conventions](../conventions.md#the-crate) describe it), which refuses to
  run without `real-directories`, and a
  fake in `knapsac::testing` that returns scripted responses and records each
  request. Define the URL in one place, and use `KNAPSAC_INDEX` in the program:
  without `real-directories` it must be a file, and a missing one or a URL is
  an error when a command needs the index. Add `index_connect_timeout` and
  `index_timeout` to the settings file of 15I4, which the program passes to
  the client. *Done when:* tests, all without the
  network, show the design's
  example being read, an unknown field being ignored, an entry called `exec`
  being invalid like any invalid name, an invalid index and one
  with another `version` giving their errors, a missing index without a copy
  giving an error, the copy being used with a warning when the server cannot be
  reached, an unchanged index not being downloaded again because the fake got
  the copy's `ETag` in `If-None-Match`, at most one request per command, a new
  index replacing the copy and then its `ETag`, a response without an `ETag`
  removing `etag`, an invalid download leaving the copy and its `ETag`
  unchanged and using the copy with a warning, the real client refusing to run
  in a test, the timeouts' defaults, values from the settings file and a
  timeout of 0 being refused, and the program without `KNAPSAC_INDEX`, or with a URL in it,
  giving its error only for a command that needs the index.
- [ ] 16I2: **Dependencies from the index** (10D7; after 16I1, 14I3). Find a
  package's repository through the index, only when the command needs it.
  Write the index's URL to the lock file, and follow a moved repository as the
  design describes. *Done when:* tests show the error for a package that the
  index does not list; that a package from the index and a Git dependency on
  the same URL are one source, and one on another URL gives the design's first
  example of [another source](../../design/versions-and-lock-file.md#another-source);
  that a build whose versions are all in the cache
  does not read the index; that a new URL in the index is written to the lock
  file with the design's message when the locked tag points to the locked
  commit; that it gives the moved-tag error when the tag does not; and that
  `--locked` fails on a new URL with the design's error, which suggests
  `knapsac update <name>`, and that this command then writes the new URL.

- [ ] **Full review** (*Procedures* in doc/dev/claude.md).

- [ ] **All checks** (*Procedures* in doc/dev/claude.md).

- [ ] **Wrap-up** (*Procedures* in doc/dev/claude.md).
