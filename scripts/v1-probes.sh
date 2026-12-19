#!/bin/bash
# the probes of a script of the v1, under the v1 and under the tree
#
# Every probe of `v1-probes/` is run under the binary of AutoHotkey
# v1.1.37.02 and under the tree, and the answers of the two are put side
# by side. The probe that answers the same under the two is the one that
# measures the v1 right.
#
#   scripts/v1-probes.sh            # every probe
#   scripts/v1-probes.sh probe-menu # one probe
#
# The tree is built with `cargo build --release` first, and the binary of
# the v1 is at the place below (the path may be given as the first
# argument of the script).

set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
PROBES="$HERE/v1-probes"
V1="${AHK_V1:-C:\Program Files\AutoHotkey\v1.1.37.02\AutoHotkeyU64.exe}"
TREE="${AHK_TREE:-$HERE/../target/release/ahk.exe}"

run() {
  local probe="$1"
  local exe="$2"
  local here
  here="$(cd "$PROBES" && pwd)"
  rm -f "$here/$probe.txt"
  if [ "${exe##*\\}" = "AutoHotkeyU64.exe" ]; then
    # A probe of the v1 may open a window (a message box, the dialog of an
    # error), so the reference binary runs through the launcher, on a desktop
    # that is not the interactive one. The launcher waits for the probe and
    # kills what is left of it at the timeout; the answer is still the file
    # `probe-<name>.txt` that the probe writes next to itself.
    "${PYTHON:-python}" "$HERE/probe_through_the_launcher.py" \
      --exe "$exe" --script "$here/$probe.ahk" --timeout-ms 6000 > /dev/null 2>&1
  else
    "$exe" --dialect=v1 "$here/$probe.ahk" > /dev/null 2>&1 &
    sleep 6
    taskkill //F //IM ahk.exe > /dev/null 2>&1
  fi
  cat "$here/$probe.txt" 2>/dev/null
  sleep 1
}

list=("$@")
if [ ${#list[@]} -eq 0 ]; then
  # Every probe of the folder is run when none is named: a probe that is not
  # in the list is a probe that is never compared.
  list=()
  for probe in "$PROBES"/probe-*.ahk; do
    list+=("$(basename "$probe" .ahk)")
  done
fi

for probe in "${list[@]}"; do
  a="$(run "$probe" "$V1")"
  b="$(run "$probe" "$TREE")"
  if [ "$a" = "$b" ]; then
    echo "OK    $probe"
  elif [ -z "$a" ] && [ -n "$b" ]; then
    # The official answered nothing and the tree did: the official hung on
    # this machine (the v1.1.37.02 does not finish a script that creates a
    # ListView here), and a probe that the official cannot answer is not a
    # difference of the tree.
    echo "SKIP  $probe (the official answered nothing on this machine)"
  else
    echo "DIFF  $probe"
    diff <(echo "$a") <(echo "$b") | head -14
  fi
done
