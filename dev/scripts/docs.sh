#!/bin/sh
# Builds the API reference, links it into the book as `doc/api`, and runs mdBook
# on the book: `serve --open` by default, or the given arguments, such as
# `build`. See doc/dev/docs.md.
set -e
cd "$(dirname "$0")/../.."
cargo doc --workspace --no-deps --document-private-items
ln -sfn ../target/doc doc/api
if [ $# -eq 0 ]; then
    set -- serve --open
fi
mdbook "$@" doc
