"""The formula of the Homebrew, from the digests of the release.

    python scripts/release/formula.py --sums dist/SHA256SUMS --version 0.6.8

The version of the formula and the digests of its two archives are the ones
of the release: the file is written by this script, and not by hand, so
that the formula of the arm never lags behind the archive of the arm.

The digests come from the `SHA256SUMS` of the release, which the workflow of
the release writes beside the archives. The file has one line per archive,
and the line is the digest, the name of the file, and the name of the file
is what the formula points at.

The formula that this script writes is the canonical one, the one of the
repository: the tap is a distribution point and not a second source of
truth.
"""

import argparse
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
FORMULA = ROOT / "Formula/ahk.rb"

# The two archives of a Mac: the one of the Intel and the one of the arm.
THE_ASSETS = {
    "x86_64-macos": "ahk-v{version}-x86_64-macos.tar.gz",
    "aarch64-macos": "ahk-v{version}-aarch64-macos.tar.gz",
}

# The floor of the machine, the way the release names it: the ARM of a Mac
# starts at Big Sur, and the Intel goes back to the Catalina. The formula
# carries the floor of the ARM, which is the higher of the two.
THE_FLOOR = "11.0"

THE_TEMPLATE = '''# SPDX-License-Identifier: AGPL-3.0-only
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
  version "{version}"

  depends_on :macos
  depends_on macos: :big_sur

  on_arm do
    url "https://github.com/danalec/ahk/releases/download/v{version}/{arm}"
    sha256 "{arm_digest}"
  end

  on_intel do
    url "https://github.com/danalec/ahk/releases/download/v{version}/{intel}"
    sha256 "{intel_digest}"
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
                 shell_output("printf 'FileAppend \"hello from homebrew\", \"*\"' | #{{bin}}/ahk")
  end
end
'''


def the_digests(sums: pathlib.Path) -> dict:
    """The digest of every archive of the release, by its name."""
    found = {}
    for line in sums.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        # The line is `<digest>  <name>` or `<digest> *<name>`: the star is
        # the mark of the binary mode, and the name is the same either way.
        match = re.match(r"^([0-9a-f]{64})\s+\*?(.+)$", line)
        if not match:
            continue
        found[match.group(2)] = match.group(1)
    return found


def the_formula(version: str, digests: dict) -> str:
    """The formula of the version, with the digests of the release."""
    arm = THE_ASSETS["aarch64-macos"].format(version=version)
    intel = THE_ASSETS["x86_64-macos"].format(version=version)
    missing = [name for name in (arm, intel) if name not in digests]
    if missing:
        raise SystemExit(
            "the sums of the release have no digest for: %s" % ", ".join(sorted(missing))
        )
    return THE_TEMPLATE.format(
        version=version,
        arm=arm,
        arm_digest=digests[arm],
        intel=intel,
        intel_digest=digests[intel],
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sums", required=True, help="the SHA256SUMS of the release")
    parser.add_argument("--version", required=True, help="the version of the release")
    parser.add_argument(
        "--check",
        action="store_true",
        help="say whether the formula is the one of the release, and change nothing",
    )
    arguments = parser.parse_args()
    version = arguments.version.lstrip("v")
    digests = the_digests(pathlib.Path(arguments.sums))
    formula = the_formula(version, digests)
    if arguments.check:
        current = FORMULA.read_text(encoding="utf-8")
        if current != formula:
            print("the formula is not the one of the release %s" % version)
            return 1
        print("the formula is the one of the release %s" % version)
        return 0
    FORMULA.write_text(formula, encoding="utf-8")
    print("the formula is written for the version %s" % version)
    return 0


if __name__ == "__main__":
    sys.exit(main())
