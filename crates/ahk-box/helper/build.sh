#!/bin/sh
# The build of the helper: the guest program of the raven (and of Wine).
#
# The helper is a freestanding Windows PE: no C runtime, the entry point
# called directly, and only kernel32 imported.
#
#   sh crates/ahk-box/helper/build.sh

set -e
here=$(dirname "$0")
cd "$here"

llvm-dlltool -d kernel32.def -l libkernel32.a
llvm-dlltool -d kernel32.def -l libkernel32_32.a -m i386

clang --target=x86_64-w64-windows-gnu -fuse-ld=lld -O2 -nostdlib \
    -fno-stack-protector -fno-builtin \
    -Wl,--entry,raven_entry,--no-insert-timestamp \
    -o helper.exe helper.c -L. -lkernel32

clang --target=i686-w64-windows-gnu -fuse-ld=lld -O2 -nostdlib \
    -fno-stack-protector -fno-builtin \
    -Wl,--entry,raven_entry,--no-insert-timestamp \
    -o helper32.exe helper.c helper32.s -L. -lkernel32_32

echo "helper.exe and helper32.exe are built."
