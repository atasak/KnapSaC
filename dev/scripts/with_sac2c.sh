#!/bin/sh
# Runs the given command with a local build of sac2c and its standard library
# in PATH, also inside the AI's sandbox, for example
# `dev/scripts/with_sac2c.sh cargo test --no-fail-fast with_the_real_sac2c`.
#
# sac2c's own sac2crc puts its temporary directories in /tmp, where the sandbox
# allows no writing, and finds the standard library through ~/.sac2crc, which
# the sandbox cannot read. So this script writes one sac2crc of its own in
# $TMPDIR/knapsac-sac2c/, from the build's sac2crc files with TMPDIR changed,
# and the standard library added, and passes it to sac2c in SAC2CRC. A link
# `sac2c` there to the build's compiler goes first in PATH. The directory is
# made again on every run, so it may be removed at any time.
#
# KNAPSAC_SAC2C_BUILD is sac2c's build directory, by default `build_p` in a
# checkout of sac2c next to this repository. KNAPSAC_STDLIB_BUILD is the
# standard library's build directory, built with that sac2c, by default
# `target/stdlib/build` in this repository. See doc/dev/claude.md#tests.
set -e
root="$(cd "$(dirname "$0")/../.." && pwd)"
build="${KNAPSAC_SAC2C_BUILD:-$root/../sac2c/build_p}"
stdlib="${KNAPSAC_STDLIB_BUILD:-$root/target/stdlib/build}"
build="$(cd "$build" && pwd)"
stdlib="$(cd "$stdlib" && pwd)"

if [ -x "$build/sac2c_p" ]; then
    postfix=_p
    prelude=sac2crc.release.prelude
elif [ -x "$build/sac2c_d" ]; then
    postfix=_d
    prelude=sac2crc.debug.prelude
else
    echo "with_sac2c.sh: no sac2c_p or sac2c_d in $build" >&2
    exit 1
fi
if [ ! -d "$stdlib/lib" ]; then
    echo "with_sac2c.sh: no standard library in $stdlib/lib" >&2
    exit 1
fi

dir="${TMPDIR:-/tmp}/knapsac-sac2c"
mkdir -p "$dir/bin" "$dir/tmp"
ln -sfn "$build/sac2c$postfix" "$dir/bin/sac2c"
rc="$dir/sac2crc"
sed "s|^TMPDIR .*|TMPDIR           :=  \"$dir/tmp\"|" "$build/sac2crc$postfix" >"$rc.new"
cat "$build/sac2crc$postfix.local" "$build/$prelude" >>"$rc.new"
cat >>"$rc.new" <<EOF

target stdlib:
TREE_OUTPUTDIR += ":$stdlib/lib"
LIB_OUTPUTDIR  += ":$stdlib/lib"

target package :: stdlib:
EOF
mv "$rc.new" "$rc"

SAC2CRC="$rc"
PATH="$dir/bin:$PATH"
export SAC2CRC PATH
exec "$@"
