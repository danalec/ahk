#!/bin/sh
# The floor of a Mac, measured on the binary itself.
#
#   scripts/macos/floor.sh <binary> [max-minos]
#
# WHY: the floor of a build is a promise about the machine the binary runs
# on, and a promise that is not measured is a promise that is guessed. The
# floor of the Windows XP is measured the same way -- by the import table of
# the PE -- and this is the Mach-O of the Mac: the load commands say which
# version of the system the binary asks for, and the libraries it links say
# which machine it needs.
#
# The script fails when:
#
#   * the binary asks for a version of the system above the floor that is
#     promised -- the promise of the release is 11.0 for the ARM of a Mac and
#     10.13 for the Intel, and the binary that asks for more does not run on
#     the machine that is older;
#   * the binary links a library that is not one of the machine itself: a
#     library of a package manager is a binary that runs on the machine that
#     has it and on no other.
#
# The measure is the one of the SDK of the day: `otool` is the tool of
# Apple, and it reads the load commands of the Mach-O as they are.

set -eu

binary="${1:-}"
promised="${2:-}"

if [ -z "$binary" ] || [ ! -f "$binary" ]; then
    echo "usage: $0 <binary> [max-minos]" >&2
    exit 2
fi

if ! command -v otool >/dev/null 2>&1; then
    echo "the tool of the SDK is not there: otool" >&2
    exit 2
fi

echo ">> the binary: $binary"
if command -v lipo >/dev/null 2>&1; then
    echo ">> the architectures: $(lipo -archs "$binary")"
fi

# -- the version of the system that the binary asks for ---------------------------

# The load commands of the Mach-O carry the version in two shapes: the
# `LC_VERSION_MIN_MACOSX` of the old ones, and the `LC_BUILD_VERSION` of the
# ones of the SDK of 11 and after. The second is the one of a binary of
# today, and the first is still the one of a binary that was built with an
# SDK of the era.
minos=$(otool -l "$binary" | awk '
    /^ *cmd LC_BUILD_VERSION$/ { build = 1; next }
    /^ *cmd LC_VERSION_MIN_MACOSX$/ { old = 1; next }
    build && /^ *minos / { print $2; exit }
    old && /^ *version / { print $2; exit }
')

if [ -z "$minos" ]; then
    echo "the binary does not say which version of the system it asks for" >&2
    exit 1
fi

echo ">> the version of the system that the binary asks for: $minos"

if [ -n "$promised" ]; then
    # The comparison is by the numbers of the version: `11.0` is not below
    # `11.0`, and `10.13` is below `11.0`.
    over=$(awk -v got="$minos" -v max="$promised" 'BEGIN {
        split(got, g, ".");
        split(max, m, ".");
        if (g[1] > m[1] || (g[1] == m[1] && (g[2] + 0) > (m[2] + 0))) {
            print "yes";
        }
    }')
    if [ -n "$over" ]; then
        echo "the binary asks for the $minos of the system, and the floor that is promised is the $promised" >&2
        exit 1
    fi
    echo ">> the floor that is promised is the $promised, and the binary stays under it"
fi

# -- the libraries that the binary links ------------------------------------------

# A library of the machine is one of `/usr/lib/` (including `/usr/lib/system/`
# and `libSystem.B.dylib`, `libobjc.A.dylib`, `libiconv.2.dylib`) or one of the
# frameworks of `/System/Library/`. Anything else -- a library of a package
# manager, a library of a folder of the person who built it -- is a machine
# that the binary needs and that the person who installs it does not have.
outside=$(otool -L "$binary" | awk '
    /^\t/ {
        if ($1 ~ /^\/usr\/lib\//) next;
        if ($1 ~ /^\/System\/Library\//) next;
        print $1;
    }
')

if [ -n "$outside" ]; then
    echo "the binary links libraries that are not of the machine:" >&2
    echo "$outside" >&2
    exit 1
fi

echo ">> every library of the binary is one of the machine"
echo ">> the floor is measured"
