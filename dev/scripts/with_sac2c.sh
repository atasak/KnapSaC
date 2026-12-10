#!/bin/sh
# Runs the given command with a build of sac2c and its standard library in
# PATH, also inside the AI's sandbox, for example
# `dev/scripts/with_sac2c.sh cargo test --no-fail-fast with_the_real_sac2c`.
#
# By default it uses the builds in target/sac/: sac2c from the submodule
# vendor/sac2c in target/sac/sac2c, and the standard library from
# vendor/stdlib, built with that sac2c, in target/sac/stdlib. It builds them
# first when they are missing, for example after `cargo clean`, which takes a
# long time. A file `knapsac-built` in a build directory says that its build
# is complete; remove it to build again. KNAPSAC_SAC2C_BUILD and
# KNAPSAC_STDLIB_BUILD name other builds instead, such as
# ../sac2c/build_p, which this script never builds. See
# doc/dev/claude.md#tests.
#
# sac2c's own sac2crc puts its temporary directories in /tmp, where the sandbox
# allows no writing. So this script writes one sac2crc of its own in
# $TMPDIR/knapsac-sac2c/, from the build's sac2crc files with TMPDIR changed,
# and the standard library added, and passes it to sac2c in SAC2CRC. sac2c
# then also reads the files in ~/.sac2crc/, so sac2c always runs with HOME set
# to the empty directory $TMPDIR/knapsac-sac2c/home: this keeps out the user's
# own files, which the sandbox cannot read anyway. The builds of sac2c and the
# standard library write files into ~/.sac2crc/ for this, so they are
# configured with HOME set to target/sac/home, where nothing reads them.
#
# The build of sac2c's runtime libraries, part of building sac2c, does not use
# SAC2CRC but the build's own sac2crc_p, so the script changes TMPDIR there
# too, to target/sac/tmp. Its install prefix target/sac/install, where nothing
# is installed, keeps sac2c from reading an installed sac2crc instead.
#
# A script `sac2c` in $TMPDIR/knapsac-sac2c/bin, which runs the build's
# compiler that way, goes first in PATH. The directory is made again on every
# run, so it may be removed at any time.
set -e
root="$(cd "$(dirname "$0")/../.." && pwd)"
sac="$root/target/sac"
build="${KNAPSAC_SAC2C_BUILD:-$sac/sac2c}"
stdlib="${KNAPSAC_STDLIB_BUILD:-$sac/stdlib}"
jobs="${CMAKE_BUILD_PARALLEL_LEVEL:-$(nproc)}"

dir="${TMPDIR:-/tmp}/knapsac-sac2c"
rc="$dir/sac2crc"
mkdir -p "$dir/bin" "$dir/tmp" "$dir/home"

if [ -z "$KNAPSAC_SAC2C_BUILD" ] && [ ! -e "$build/knapsac-built" ]; then
    echo "with_sac2c.sh: building sac2c in $build" >&2
    mkdir -p "$sac/home"
    HOME="$sac/home" cmake -S "$root/vendor/sac2c" -B "$build" \
        -DCMAKE_BUILD_TYPE=RELEASE -DCMAKE_INSTALL_PREFIX="$sac/install"
    # The build of sac2c's runtime libraries runs sac2c with the build's own
    # sac2crc_p, so its TMPDIR is changed there.
    mkdir -p "$sac/tmp"
    sed -i "s|^TMPDIR .*|TMPDIR           :=  \"$sac/tmp\"|" "$build/sac2crc_p"
    sac2c_needs_build=yes
fi
build="$(cd "$build" && pwd)"
if [ -n "$KNAPSAC_STDLIB_BUILD" ]; then
    stdlib="$(cd "$stdlib" && pwd)"
fi

if [ -f "$build/sac2crc_p" ]; then
    postfix=_p
    prelude=sac2crc.release.prelude
elif [ -f "$build/sac2crc_d" ]; then
    postfix=_d
    prelude=sac2crc.debug.prelude
else
    echo "with_sac2c.sh: no sac2crc_p or sac2crc_d in $build" >&2
    exit 1
fi

# The sac2crc is written before sac2c is built, because the builds need it
# too. The standard library's directory may not exist yet.
sed "s|^TMPDIR .*|TMPDIR           :=  \"$dir/tmp\"|" "$build/sac2crc$postfix" >"$rc.new"
cat "$build/sac2crc$postfix.local" "$build/$prelude" >>"$rc.new"
cat >>"$rc.new" <<EOF

target stdlib:
TREE_OUTPUTDIR += ":$stdlib/lib"
LIB_OUTPUTDIR  += ":$stdlib/lib"

target package :: stdlib:
EOF
mv "$rc.new" "$rc"

if [ -n "$sac2c_needs_build" ]; then
    HOME="$dir/home" SAC2CRC="$rc" cmake --build "$build" -j "$jobs"
    touch "$build/knapsac-built"
fi

if [ ! -x "$build/sac2c$postfix" ]; then
    echo "with_sac2c.sh: no sac2c$postfix in $build" >&2
    exit 1
fi

if [ -z "$KNAPSAC_STDLIB_BUILD" ] && [ ! -e "$stdlib/knapsac-built" ]; then
    echo "with_sac2c.sh: building the standard library in $stdlib" >&2
    mkdir -p "$sac/home"
    HOME="$sac/home" SAC2CRC="$rc" cmake -S "$root/vendor/stdlib" -B "$stdlib" \
        -DSAC2C_EXEC="$build/sac2c$postfix"
    HOME="$dir/home" SAC2CRC="$rc" cmake --build "$stdlib" -j "$jobs"
    touch "$stdlib/knapsac-built"
fi
if [ ! -d "$stdlib/lib" ]; then
    echo "with_sac2c.sh: no standard library in $stdlib/lib" >&2
    exit 1
fi

cat >"$dir/bin/sac2c.new" <<EOF
#!/bin/sh
HOME="$dir/home" exec "$build/sac2c$postfix" "\$@"
EOF
chmod +x "$dir/bin/sac2c.new"
mv "$dir/bin/sac2c.new" "$dir/bin/sac2c"

SAC2CRC="$rc"
PATH="$dir/bin:$PATH"
export SAC2CRC PATH
exec "$@"
