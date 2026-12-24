# SPDX-License-Identifier: AGPL-3.0-only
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
  license "AGPL-3.0-only"
  version "0.9.16"

  depends_on :macos
  depends_on macos: :big_sur

  on_arm do
    url "https://github.com/danalec/ahk/releases/download/v0.9.16/ahk-v0.9.16-aarch64-macos.tar.gz"
    sha256 "464b8723d91de7476e77f14901dc4ebede17fd3d4d5b7562f4d5036dd6611ccc"
  end

  on_intel do
    url "https://github.com/danalec/ahk/releases/download/v0.9.16/ahk-v0.9.16-x86_64-macos.tar.gz"
    sha256 "37f03d40e80e5424158e2484f095c8c5e7bf39580fc3f04eb6b7d40567f1383f"
  end

  def install
    libexec.install "ahk"
    libexec.install "helper" if (buildpath/"helper").exist?
    bin.install_symlink libexec/"ahk"
    doc.install "README.md"
    prefix.install "LICENSE" if (buildpath/"LICENSE").exist?
    prefix.install "LICENSE-COMMERCIAL" if (buildpath/"LICENSE-COMMERCIAL").exist?
  end

  test do
    # The script goes in by the standard input, the way the runner of the
    # tree reads it: the herestring is a bashism, and the shell of the
    # formula is not always a bash.
    assert_match "hello from homebrew",
                 shell_output("printf 'FileAppend "hello from homebrew", "*"' | #{bin}/ahk")
  end
end
