#!/bin/sh
# The binary of a Mac: the build, the smoke test and the archive.
#
#   scripts/release/build-macos.sh <target> <asset>
#
# WHY a script and not the steps of the workflow: the binary of the arm is
# built in two places -- on the runner of the arm, which is native, and on
# the runner of the Intel, which is the fallback for the times the queue of
# the arm cancels the job -- and the two have to make the same archive, with
# the same smoke test and the same digest.
#
# The version of the tree is the version of the release, and the workflow
# that calls this script has it in the environment as `VERSION`.

set -eu

target="$1"
asset="$2"

if [ -z "$target" ] || [ -z "$asset" ]; then
    echo "usage: $0 <target> <asset>" >&2
    exit 2
fi

if [ -z "${VERSION:-}" ]; then
    echo "the VERSION of the release is not in the environment" >&2
    exit 2
fi

# The floor of the machine the binary runs on. The ARM of a Mac starts at
# Big Sur, and the Intel goes back to the Catalina: the two numbers are the
# ones the SDK of the day fixes, and the binary that names a higher one does
# not run on the machine that is older.
case "$target" in
    aarch64-apple-darwin) export MACOSX_DEPLOYMENT_TARGET=11.0 ;;
    x86_64-apple-darwin) export MACOSX_DEPLOYMENT_TARGET=10.13 ;;
    *) echo "the target $target is not one of the Mac" >&2; exit 2 ;;
esac

echo ">> building the $target (floor $MACOSX_DEPLOYMENT_TARGET)"
cargo build --release --locked -p ahk-cli --target "$target"

binary="target/${target}/release/ahk"

# The floor of the machine is measured on the binary itself: the promise of
# the release is a promise about the machine, and a promise that is not
# measured is a promise that is guessed.
sh scripts/macos/floor.sh "$binary" "$MACOSX_DEPLOYMENT_TARGET"

# The binary that was just built answers with a report, and it says which
# surfaces it carries: a release that does not run is not a release, and
# this is what says so before it is attached.
echo ">> the binary runs"
"$binary" --surface | tail -n 1
"$binary" --surface --dialect=v1 | tail -n 1
# The script of the smoke test writes a file, and the file goes in the
# folder of the temporary files of the machine and not in the tree.
smoke=$(mktemp -d)
(cd "$smoke" && echo 'FileAppend "release", "*"' | "$OLDPWD/$binary") |
    grep -q '"output":\["release"\]'
rm -rf "$smoke"

# The archive is named after the release and the platform, and it holds the
# runner, the licence and the notes of the runner.
name="ahk-v${VERSION}-${asset}"
mkdir -p "dist/$name"
cp "$binary" "dist/$name/ahk"
cp LICENSE "dist/$name/LICENSE"
cp LICENSE-COMMERCIAL "dist/$name/LICENSE-COMMERCIAL"
cp README.md "dist/$name/README.md"

# The helper of the window of a script is a program of its own, and the
# runner looks for it under `helper/` beside itself: the archive carries it,
# or the window of the script of a user of the release does not exist.
mkdir -p "dist/$name/helper"
cp crates/ahk-box/helper/ahk-gui-mac.py "dist/$name/helper/ahk-gui-mac.py"

cd dist
tar -czf "${name}.tar.gz" "$name"
# The checksum is what a user checks the download against, so it is made
# here, beside the file it describes.
if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "${name}.tar.gz" > "${name}.tar.gz.sha256"
else
    shasum -a 256 "${name}.tar.gz" > "${name}.tar.gz.sha256"
fi
ls -la
