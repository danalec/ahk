"""Generate and verify WinGet manifests (`danalec.ahk*.yaml`) from SHA256SUMS.

    python3 scripts/release/winget.py --sums dist/SHA256SUMS --version 0.9.8
    python3 scripts/release/winget.py --check
"""

import argparse
import datetime
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
DEFAULT_OUT_DIR = ROOT / ".winget"

ASSETS = {
    "x64": "ahk-v{version}-x86_64-windows.zip",
    "arm64": "ahk-v{version}-aarch64-windows.zip",
}

VERSION_TEMPLATE = """# yaml-language-server: $schema=https://aka.ms/winget-manifest.version.1.28.0.schema.json
# SPDX-License-Identifier: Apache-2.0
PackageIdentifier: danalec.ahk
PackageVersion: {version}
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.28.0
"""

LOCALE_TEMPLATE = """# yaml-language-server: $schema=https://aka.ms/winget-manifest.defaultLocale.1.28.0.schema.json
# SPDX-License-Identifier: Apache-2.0
PackageIdentifier: danalec.ahk
PackageVersion: {version}
PackageLocale: en-US
Publisher: danalec
PublisherUrl: https://github.com/danalec
PublisherSupportUrl: https://github.com/danalec/ahk/issues
PrivacyUrl: https://github.com/danalec/ahk/blob/master/PRIVACY.md
Author: Dan Alec Yamaguchi
PackageName: ahk
PackageUrl: https://github.com/danalec/ahk
License: Apache-2.0
LicenseUrl: https://github.com/danalec/ahk/blob/master/LICENSE
Copyright: Copyright (c) 2026 Dan Alec Yamaguchi
ShortDescription: An AutoHotkey interpreter written in Rust
Description: |-
  ahk is an AutoHotkey interpreter written in Rust: a lexer, an AST, a
  parser, a runtime, the built-in names, and the class library across
  AutoHotkey v2 (default), v1, v2.1, KeySharp, and AutoHotkey_H.

    echo 'MsgBox "hello"' | ahk --auto-ok

  Supports structured JSON reporting, standalone script compilation, Window Spy,
  DBGp debugging, and an integrated MCP server (ahk --mcp).
Moniker: ahk
Tags:
  - autohotkey
  - ahk
  - scripting
  - interpreter
  - automation
  - keyboard
  - mcp
ReleaseNotesUrl: https://github.com/danalec/ahk/releases/tag/v{version}
ManifestType: defaultLocale
ManifestVersion: 1.28.0
"""

INSTALLER_TEMPLATE = """# yaml-language-server: $schema=https://aka.ms/winget-manifest.installer.1.28.0.schema.json
# SPDX-License-Identifier: Apache-2.0
# The portable Windows archives were built and smoked on CI runners, and their
# real SHA-256 digests and release date come from SHA256SUMS. Each ZIP packs its
# files inside a versioned subfolder (`ahk-v<version>-<arch>-windows\\ahk.exe`),
# so NestedInstallerFiles carries the per-architecture RelativeFilePath.
PackageIdentifier: danalec.ahk
PackageVersion: {version}
MinimumOSVersion: 10.0.17763.0
InstallerType: zip
NestedInstallerType: portable
InstallModes:
  - silent
  - interactive
UpgradeBehavior: uninstallPrevious
ReleaseDate: {release_date}
Installers:
  - Architecture: x64
    InstallerUrl: https://github.com/danalec/ahk/releases/download/v{version}/{x64_asset}
    InstallerSha256: {x64_sha256}
    NestedInstallerFiles:
      - RelativeFilePath: ahk-v{version}-x86_64-windows\\ahk.exe
        PortableCommandAlias: ahk
  - Architecture: arm64
    InstallerUrl: https://github.com/danalec/ahk/releases/download/v{version}/{arm64_asset}
    InstallerSha256: {arm64_sha256}
    NestedInstallerFiles:
      - RelativeFilePath: ahk-v{version}-aarch64-windows\\ahk.exe
        PortableCommandAlias: ahk
ManifestType: installer
ManifestVersion: 1.28.0
"""


def parse_sums(sums_path: pathlib.Path) -> dict[str, str]:
    """Parse SHA256SUMS lines into `{filename: UPPERCASE_SHA256}`."""
    digests: dict[str, str] = {}
    for line in sums_path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        match = re.match(r"^([0-9a-fA-F]{64})\s+\*?(.+)$", line)
        if match:
            digests[match.group(2)] = match.group(1).upper()
    return digests


def render_manifests(
    version: str, digests: dict[str, str], release_date: str
) -> dict[str, str]:
    """Render all three WinGet manifest files for the given version and digests."""
    x64_asset = ASSETS["x64"].format(version=version)
    arm64_asset = ASSETS["arm64"].format(version=version)
    missing = [name for name in (x64_asset, arm64_asset) if name not in digests]
    if missing:
        raise SystemExit(
            "SHA256SUMS is missing digests for: %s" % ", ".join(sorted(missing))
        )
    return {
        "danalec.ahk.yaml": VERSION_TEMPLATE.format(version=version),
        "danalec.ahk.locale.en-US.yaml": LOCALE_TEMPLATE.format(version=version),
        "danalec.ahk.installer.yaml": INSTALLER_TEMPLATE.format(
            version=version,
            release_date=release_date,
            x64_asset=x64_asset,
            x64_sha256=digests[x64_asset],
            arm64_asset=arm64_asset,
            arm64_sha256=digests[arm64_asset],
        ),
    }


def extract_field(text: str, key: str) -> str | None:
    match = re.search(rf"^{re.escape(key)}:\s*(.+?)\s*$", text, re.MULTILINE)
    return match.group(1) if match else None


def check_consistency(out_dir: pathlib.Path, expected_version: str | None) -> list[str]:
    """Validate internal consistency of existing WinGet manifests when `--sums` is omitted."""
    errors: list[str] = []
    version_path = out_dir / "danalec.ahk.yaml"
    locale_path = out_dir / "danalec.ahk.locale.en-US.yaml"
    installer_path = out_dir / "danalec.ahk.installer.yaml"
    for path in (version_path, locale_path, installer_path):
        if not path.is_file():
            errors.append(f"missing manifest file: {path}")
    if errors:
        return errors

    ver_text = version_path.read_text(encoding="utf-8")
    loc_text = locale_path.read_text(encoding="utf-8")
    ins_text = installer_path.read_text(encoding="utf-8")

    versions = {
        "version": extract_field(ver_text, "PackageVersion"),
        "locale": extract_field(loc_text, "PackageVersion"),
        "installer": extract_field(ins_text, "PackageVersion"),
    }
    if any(v is None for v in versions.values()) or len(set(versions.values())) != 1:
        errors.append(f"mismatched PackageVersion across manifests: {versions}")
    version = versions["version"] or ""
    if expected_version and version != expected_version:
        errors.append(f"expected PackageVersion {expected_version}, found {version}")

    release_notes = extract_field(loc_text, "ReleaseNotesUrl")
    expected_notes = f"https://github.com/danalec/ahk/releases/tag/v{version}"
    if release_notes != expected_notes:
        errors.append(f"ReleaseNotesUrl mismatch: {release_notes!r} != {expected_notes!r}")

    release_date = extract_field(ins_text, "ReleaseDate") or ""
    if not re.match(r"^\d{4}-\d{2}-\d{2}$", release_date):
        errors.append(f"invalid ReleaseDate format: {release_date!r}")

    for arch, asset_tpl in ASSETS.items():
        asset = asset_tpl.format(version=version)
        expected_url = f"https://github.com/danalec/ahk/releases/download/v{version}/{asset}"
        block = re.search(
            rf"-\s+Architecture:\s*{arch}\s*\n\s+InstallerUrl:\s*(\S+)\s*\n\s+InstallerSha256:\s*([0-9A-Za-z]+)",
            ins_text,
        )
        if not block:
            errors.append(f"missing installer block for architecture {arch}")
            continue
        url, sha = block.group(1), block.group(2)
        if url != expected_url:
            errors.append(f"{arch} InstallerUrl mismatch: {url!r} != {expected_url!r}")
        if not re.match(r"^[0-9A-F]{64}$", sha):
            errors.append(f"{arch} InstallerSha256 is not 64 uppercase hex chars: {sha!r}")
    return errors


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sums", help="path to SHA256SUMS of the release")
    parser.add_argument("--version", help="release version (with or without leading v)")
    parser.add_argument(
        "--date",
        default=datetime.date.today().isoformat(),
        help="ReleaseDate in YYYY-MM-DD format (defaults to today)",
    )
    parser.add_argument(
        "--out-dir",
        type=pathlib.Path,
        default=DEFAULT_OUT_DIR,
        help="target directory containing danalec.ahk*.yaml",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="verify manifests match expected schema/digests without writing files",
    )
    args = parser.parse_args()
    version = args.version.lstrip("v") if args.version else None

    if not args.sums:
        if not args.check:
            raise SystemExit("--sums and --version are required unless --check is passed")
        errors = check_consistency(args.out_dir, version)
        if errors:
            for err in errors:
                print(f"winget manifest error: {err}", file=sys.stderr)
            return 1
        print("winget manifests are consistent")
        return 0

    if not version:
        raise SystemExit("--version is required when --sums is provided")
    digests = parse_sums(pathlib.Path(args.sums))
    rendered = render_manifests(version, digests, args.date)

    if args.check:
        for name, expected in rendered.items():
            path = args.out_dir / name
            current = path.read_text(encoding="utf-8").replace("\r\n", "\n") if path.is_file() else ""
            if current != expected:
                print(f"winget manifest differs: {path}", file=sys.stderr)
                return 1
        print(f"winget manifests match release {version}")
        return 0

    args.out_dir.mkdir(parents=True, exist_ok=True)
    for name, content in rendered.items():
        (args.out_dir / name).write_text(content, encoding="utf-8", newline="\n")
    print(f"wrote winget manifests for version {version} in {args.out_dir}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
