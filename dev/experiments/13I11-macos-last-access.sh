#!/bin/sh
# Step 13I11: does APFS update a file's time of last access (atime) when a
# program loads a library?
#
# KnapSaC's `cache list` / `cache clean` take the last access of a build
# entry's module libraries as one of its times of last use. This script checks
# on macOS whether reading a library, dlopen()ing it, or starting a program
# that is linked against it (through an rpath, as sac2c links) changes its
# atime, and whether that depends on how old the atime is (as with Linux's
# relatime).
#
# Usage:   sh 13I11-macos-last-access.sh [parent-directory]
#
# It needs the C compiler of the Command Line Tools (xcode-select --install).
# No sudo. It works only in a new directory made with mktemp -d in
# [parent-directory] (default: $TMPDIR), and removes only that directory at the
# end (set KEEP=1 to keep it). Paste back everything it prints.

set -u

parent=${1:-${TMPDIR:-/tmp}}
work=$(mktemp -d "${parent%/}/knapsac-atime-XXXXXX") || {
    echo "ERROR: mktemp -d failed in $parent"
    exit 1
}
summary="$work/summary.txt"
: > "$summary"

section() {
    echo
    echo "=== $1 ==="
}

# ---------------------------------------------------------------------------
section "1. System"
echo "date:        $(date -u '+%Y-%m-%dT%H:%M:%SZ')"
sw_vers
echo "uname:       $(uname -a)"
echo "kern.osversion: $(sysctl -n kern.osversion 2>/dev/null)"

# ---------------------------------------------------------------------------
section "2. File system of the test directory"
echo "test directory: $work"
dev=$(df -P "$work" | tail -n 1 | awk '{print $1}')
echo "device: $dev"
echo "df:"
df -P "$work"
echo "mount line (look for noatime / strictatime):"
mount | grep "^$dev on " || echo "  (no mount line found for $dev)"
echo "diskutil info (selected):"
diskutil info "$dev" 2>/dev/null \
    | grep -E 'Volume Name|Mount Point|File System Personality|Type \(Bundle\)|APFS Container|Volume Used Space|Read-Only|Owners|Encrypted' \
    || echo "  (diskutil info gave nothing)"
echo
echo "for comparison, KnapSaC's default cache location ~/Library/Caches:"
df -P "$HOME/Library/Caches" 2>/dev/null || echo "  (not found)"
cdev=$(df -P "$HOME/Library/Caches" 2>/dev/null | tail -n 1 | awk '{print $1}')
if [ -n "$cdev" ]; then
    mount | grep "^$cdev on " || echo "  (no mount line found for $cdev)"
fi

# ---------------------------------------------------------------------------
section "3. Tools"
if ! xcode-select -p >/dev/null 2>&1; then
    echo "ERROR: the Command Line Tools are not installed (xcode-select -p failed)."
    echo "Install them with: xcode-select --install   and run this script again."
    echo "test directory left at: $work"
    exit 1
fi
echo "xcode-select -p: $(xcode-select -p)"
cc --version 2>&1 | head -n 1

mkdir "$work/tools" "$work/build"

cat > "$work/tools/times.c" <<'EOF'
#include <stdio.h>
#include <sys/stat.h>
int main(int argc, char **argv) {
    struct stat s;
    if (argc != 2 || stat(argv[1], &s) != 0) { perror("stat"); return 1; }
    printf("%ld.%09ld %ld.%09ld\n",
           (long)s.st_atimespec.tv_sec, (long)s.st_atimespec.tv_nsec,
           (long)s.st_mtimespec.tv_sec, (long)s.st_mtimespec.tv_nsec);
    return 0;
}
EOF

cat > "$work/build/probe.c" <<'EOF'
#include <dlfcn.h>
#include <stdio.h>
int knapsac_probe(void) {
    Dl_info i;
    if (dladdr((void *)knapsac_probe, &i) && i.dli_fname)
        printf("    library loaded from: %s\n", i.dli_fname);
    return 42;
}
EOF

cat > "$work/build/linked.c" <<'EOF'
extern int knapsac_probe(void);
int main(void) { return knapsac_probe() == 42 ? 0 : 1; }
EOF

cat > "$work/tools/dl.c" <<'EOF'
#include <dlfcn.h>
#include <stdio.h>
int main(int argc, char **argv) {
    void *h = dlopen(argv[1], RTLD_NOW);
    if (!h) { printf("    dlopen failed: %s\n", dlerror()); return 1; }
    int (*f)(void) = (int (*)(void))dlsym(h, "knapsac_probe");
    if (!f) { printf("    dlsym failed: %s\n", dlerror()); return 1; }
    return f() == 42 ? 0 : 1;
}
EOF

cc -O0 -o "$work/tools/times" "$work/tools/times.c" || { echo "ERROR: cc failed"; exit 1; }
cc -O0 -o "$work/tools/dl" "$work/tools/dl.c" || { echo "ERROR: cc failed"; exit 1; }
cc -O0 -dynamiclib -install_name @rpath/libknapsacprobe.dylib \
    -o "$work/build/libknapsacprobe.dylib" "$work/build/probe.c" \
    || { echo "ERROR: cc failed"; exit 1; }
echo "built the helpers and libknapsacprobe.dylib"

times_of() {
    "$work/tools/times" "$1"
}

show() {
    # $1 label, $2 file
    t=$(times_of "$2")
    a=${t% *}
    m=${t#* }
    echo "  $1: atime=$a ($(date -r "${a%.*}" '+%Y-%m-%d %H:%M:%S')) mtime=$m ($(date -r "${m%.*}" '+%Y-%m-%d %H:%M:%S'))"
    echo "    stat -f: $(stat -f 'atime=%Sa mtime=%Sm' -t '%Y-%m-%d %H:%M:%S' "$2")"
}

atime_of() {
    t=$(times_of "$1")
    echo "${t% *}"
}

# ---------------------------------------------------------------------------
# One case: a fresh copy of the library in its own directory, with its times
# set as the scenario says, then one action.
#   $1 case number, $2 scenario, $3 mtime offset, $4 atime offset (date -v),
#   $5 action: none | read | dlopen | linked
run_case() {
    n=$1 scen=$2 moff=$3 aoff=$4 action=$5
    dir="$work/case-$n"
    mkdir "$dir"
    lib="$dir/libknapsacprobe.dylib"
    cp "$work/build/libknapsacprobe.dylib" "$lib"
    if [ "$action" = linked ]; then
        # Linking reads the library, so link before the times are set.
        cc -O0 -o "$dir/prog" "$work/build/linked.c" -L"$dir" -lknapsacprobe \
            -Wl,-rpath,"$dir" || { echo "  ERROR: linking failed"; return; }
    fi
    touch -m -t "$(date -v"$moff" '+%Y%m%d%H%M.%S')" "$lib"
    touch -a -t "$(date -v"$aoff" '+%Y%m%d%H%M.%S')" "$lib"

    section "case $n: scenario=$scen (mtime $moff, atime $aoff), action=$action"
    if [ "$action" = linked ]; then
        echo "  otool -L prog:"
        otool -L "$dir/prog" | sed 's/^/    /'
    fi
    sleep 2
    show "before" "$lib"
    before=$(atime_of "$lib")
    sleep 2
    echo "  action at $(date '+%Y-%m-%d %H:%M:%S'):"
    case $action in
        none)   echo "    (nothing; only stat)" ;;
        read)   cat "$lib" > /dev/null; echo "    cat > /dev/null, exit $?" ;;
        dlopen) "$work/tools/dl" "$lib"; echo "    dlopen program exit $?" ;;
        linked) "$dir/prog"; echo "    linked program exit $? (0 = it loaded and called the library)" ;;
    esac
    sleep 2
    show "after" "$lib"
    after=$(atime_of "$lib")
    if [ "$before" = "$after" ]; then r1=UNCHANGED; else r1=CHANGED; fi
    line="case $n  $scen  $action: atime $r1"

    if [ "$action" = linked ] || [ "$action" = dlopen ] || [ "$action" = read ]; then
        sleep 2
        echo "  same action again at $(date '+%Y-%m-%d %H:%M:%S'):"
        case $action in
            read)   cat "$lib" > /dev/null; echo "    cat > /dev/null, exit $?" ;;
            dlopen) "$work/tools/dl" "$lib"; echo "    dlopen program exit $?" ;;
            linked) "$dir/prog"; echo "    linked program exit $?" ;;
        esac
        sleep 2
        show "after again" "$lib"
        again=$(atime_of "$lib")
        if [ "$after" = "$again" ]; then r2=UNCHANGED; else r2=CHANGED; fi
        line="$line; second time: atime $r2"
    fi
    echo "  RESULT: $line"
    echo "$line" >> "$summary"
}

section "4. Cases"
echo "Scenarios (as Linux relatime would treat them):"
echo "  recent       mtime 2h ago, atime 1h ago: atime after mtime, under a day old (relatime: no update)"
echo "  day-old      mtime 3d ago, atime 2d ago: atime over a day old (relatime: update)"
echo "  before-mtime mtime 1h ago, atime 2h ago: atime before mtime (relatime: update)"
echo "Actions: none (control), read (cat), dlopen, linked (run a program linked"
echo "with -Wl,-rpath, as sac2c links; this is the case KnapSaC relies on)."

n=0
for scen in recent day-old before-mtime; do
    case $scen in
        recent)       moff=-2H; aoff=-1H ;;
        day-old)      moff=-3d; aoff=-2d ;;
        before-mtime) moff=-1H; aoff=-2H ;;
    esac
    for action in none read dlopen linked; do
        n=$((n + 1))
        run_case "$n" "$scen" "$moff" "$aoff" "$action"
    done
done

# ---------------------------------------------------------------------------
section "5. Summary"
sw_vers | tr '\n' ' '
echo
echo "mount: $(mount | grep "^$dev on ")"
cat "$summary"
echo
echo "Questions:"
echo "  Q1 does reading the file update atime?             -> see 'read' lines"
echo "  Q2 does dlopen() of the library update atime?      -> see 'dlopen' lines"
echo "  Q3 does starting a linked program update atime?    -> see 'linked' lines (what KnapSaC relies on)"
echo "  Q4 does it depend on the age of atime (relatime)?  -> compare 'recent' with 'day-old' and 'before-mtime'"
echo "  'none' lines must be UNCHANGED, or the measurement itself changes atime."

if [ "${KEEP:-0}" = 1 ]; then
    echo
    echo "kept: $work"
else
    rm -rf "$work"
fi
echo
echo "=== end: paste everything from '=== 1. System' to here ==="
