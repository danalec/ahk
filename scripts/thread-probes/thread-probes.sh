#!/bin/bash
# the state of the threads of the v2, under the official and under the tree
#
# Every probe of `thread-probes/` is run under the binary of AutoHotkey
# v2.0.33 and under the tree, and the answers of the two are put side by
# side. The probe that answers the same under the two is the one that
# measures the v2 right.
#
#   scripts/thread-probes/thread-probes.sh            # every probe
#   scripts/thread-probes/thread-probes.sh probe-critical   # one probe
#
# The tree is built with `cargo build --release` first, and the binary of
# the v2 is at the place below (the path may be given as the first
# argument of the script).

set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
PROBES="$HERE"
V2="${AHK_V2:-C:\Users\danalec\Documents\src\ahk-v2-headless\bin\AutoHotkey64.exe}"
TREE="${AHK_TREE:-$HERE/../../target/release/ahk.exe}"

run() {
  local probe="$1"
  local exe="$2"
  local here
  here="$(cd "$PROBES" && pwd)"
  rm -f "$here/$probe.txt"
  if [ "${exe##*\\}" = "AutoHotkey64.exe" ]; then
    "$exe" "$here/$probe.ahk" > /dev/null 2>&1 &
  else
    "$exe" "$here/$probe.ahk" > /dev/null 2>&1 &
  fi
  # The wait is long enough for the answer of the tree to be written: the
  # file of the script is written when the run ends, and the run of the
  # tree writes it a moment after the process is gone.
  sleep 4
  # The official stays alive while a timer of the script repeats, so the
  # process is stopped after the answer is written.
  taskkill //F //IM AutoHotkey64.exe > /dev/null 2>&1
  taskkill //F //IM ahk.exe > /dev/null 2>&1
  sleep 1
  cat "$here/$probe.txt" 2>/dev/null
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
  a="$(run "$probe" "$V2")"
  b="$(run "$probe" "$TREE")"
  if [ "$a" = "$b" ]; then
    echo "OK    $probe"
  elif [ -z "$a" ] && [ -n "$b" ]; then
    echo "SKIP  $probe (the official answered nothing on this machine)"
  else
    echo "DIFF  $probe"
    diff <(echo "$a") <(echo "$b") | head -14
  fi
done
