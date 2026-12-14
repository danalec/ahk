#!/bin/bash
# the state of the keyboard, under the two backends of the box
#
# The probes of this folder are run under the backend of X11 and under the
# backend of the lab (the Wayland one), and the answers are put side by
# side. The two must answer the same: the state of the keyboard is the
# state of the machine, and not a property of the backend.
#
#   scripts/keyboard-probes.sh            # every probe
#
# The tree is built with `cargo build --release` first, and the binary is
# at the place below (the path may be given as the first argument of the
# script).

set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
TREE="${AHK_TREE:-$HERE/../../target/release/ahk}"
DISPLAY="${DISPLAY:-:0}"

run() {
  local probe="$1"
  local backend="$2"
  rm -f "$HERE/$probe.txt"
  AHK_DESKTOP="$backend" DISPLAY="$DISPLAY" "$TREE" "$HERE/$probe.ahk" > /dev/null 2>&1
  cat "$HERE/$probe.txt" 2>/dev/null
}

for backend in x11 lab; do
  echo "=== $backend ==="
  echo "  state : $(run probe-key-state "$backend")"
  # The key that the script holds down is released when the script ends:
  # the second probe holds it and ends, and the third one asks.
  rm -f "$HERE/probe-key-hold.txt" "$HERE/probe-key-check.txt"
  AHK_DESKTOP="$backend" DISPLAY="$DISPLAY" \
    "$TREE" "$HERE/probe-key-hold.ahk" > /dev/null 2>&1
  AHK_DESKTOP="$backend" DISPLAY="$DISPLAY" \
    "$TREE" "$HERE/probe-key-check.ahk" > /dev/null 2>&1
  echo "  hold  : $(cat "$HERE/probe-key-hold.txt" 2>/dev/null)"
  echo "  check : $(cat "$HERE/probe-key-check.txt" 2>/dev/null)"
done
