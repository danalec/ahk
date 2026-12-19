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
  version "0.9.12"

  depends_on :macos
  depends_on macos: :big_sur

  on_arm do
    url "https://github.com/danalec/ahk/releases/download/v0.9.12/ahk-v0.9.12-aarch64-macos.tar.gz"
    sha256 "c02c7f987539aaf8f5dfa865c15fc5601d93fab371248b39bad6cc8e3f9b3c7d"
  end

  on_intel do
    url "https://github.com/danalec/ahk/releases/download/v0.9.12/ahk-v0.9.12-x86_64-macos.tar.gz"
    sha256 "8d684172b6953013800813cdf2a0129f97721c84c14ce4f53cf480706599e734"
  end

  def install
    libexec.install "ahk"
    libexec.install "helper" if (buildpath/"helper").exist?
    bin.install_symlink libexec/"ahk"
    doc.install "README.md"
    prefix.install "LICENSE" if (buildpath/"LICENSE").exist?
  end

  test do
    # The script goes in by the standard input, the way the runner of the
    # tree reads it: the herestring is a bashism, and the shell of the
    # formula is not always a bash.
    assert_match "hello from homebrew",
                 shell_output("printf 'FileAppend "hello from homebrew", "*"' | #{bin}/ahk")
  end
end
