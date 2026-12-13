# SPDX-License-Identifier: Apache-2.0
#
# The Homebrew formula for ahk.
#
# The package installs the prebuilt macOS archives of the release, pinned to
# the SHA256 of the file each one names. The URLs and the digests below are
# the ones of the release, and the tap is a distribution point, not a
# second source of truth: the canonical file is this one, in the repository of
# the project.
#
# This file is written by `scripts/release/formula.py`, and not by hand: the
# digests are the ones of the `SHA256SUMS` of the release.
class Ahk < Formula
  desc "An AutoHotkey interpreter written in Rust, with a desktop backend for driving a Linux machine"
  homepage "https://github.com/danalec/ahk"
  license "Apache-2.0"
  version "0.9.4"

  depends_on :macos
  required_macos_version "11.0"

  on_arm do
    url "https://github.com/danalec/ahk/releases/download/v0.9.4/ahk-v0.9.4-aarch64-macos.tar.gz"
    sha256 "aa1f8e88d54cb387e7d12b8720d5cea42f10eff50085c15a75fc894d92bc5c8a"
  end

  on_intel do
    url "https://github.com/danalec/ahk/releases/download/v0.9.4/ahk-v0.9.4-x86_64-macos.tar.gz"
    sha256 "cdf2e3b3afea01cac6753d1b066a8d6c5b4a694b6b10ae526c6a6c940d8f487e"
  end

  def install
    bin.install "ahk"
    doc.install "README.md"
    license.install "LICENSE"
  end

  test do
    # The script goes in by the standard input, the way the runner of the
    # tree reads it: the herestring is a bashism, and the shell of the
    # formula is not always a bash.
    assert_match "hello from homebrew",
                 shell_output("printf 'Msg \"hello from homebrew\"' | #{bin}/ahk")
  end
end
