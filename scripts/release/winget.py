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

NESTED_PATHS = {
    "x64": r"ahk-v{version}-x86_64-windows\ahk.exe",
    "arm64": r"ahk-v{version}-aarch64-windows\ahk.exe",
}

EXPECTED_SCHEMA_VERSION = "1.28.0"
EXPECTED_PRIVACY_URL = "https://github.com/danalec/ahk/blob/master/PRIVACY.md"

VERSION_TEMPLATE = """# yaml-language-server: $schema=https://aka.ms/winget-manifest.version.1.28.0.schema.json
# SPDX-License-Identifier: AGPL-3.0-only
PackageIdentifier: danalec.ahk
PackageVersion: {version}
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.28.0
"""

LOCALE_TEMPLATE = """# yaml-language-server: $schema=https://aka.ms/winget-manifest.defaultLocale.1.28.0.schema.json
# SPDX-License-Identifier: AGPL-3.0-only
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
License: AGPL-3.0-only + Commercial
LicenseUrl: https://github.com/danalec/ahk/blob/master/LICENSE
Copyright: Copyright (c) 2026 Dan Alec <danalec@gmail.com>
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
# SPDX-License-Identifier: AGPL-3.0-only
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
    match = re.search(rf"^\s*{re.escape(key)}:\s*(.+?)\s*$", text, re.MULTILINE)
    return match.group(1) if match else None


def installer_entries(ins_text: str) -> list[tuple[str, str]]:
    """Split `Installers:` into `(arch, entry_text)` blocks scoped to each `- Architecture:`."""
    entries: list[tuple[str, list[str]]] = []
    for line in ins_text.splitlines():
        m = re.match(r"^\s*-\s+Architecture:\s*(\S+)\s*$", line)
        if m:
            entries.append((m.group(1), [line]))
        elif entries:
            if re.match(r"^[A-Za-z]", line):
                break
            entries[-1][1].append(line)
    return [(arch, "\n".join(lines)) for arch, lines in entries]


def check_consistency(
    out_dir: pathlib.Path,
    expected_version: str | None,
    repo_root: pathlib.Path = ROOT,
) -> list[str]:
    """Validate internal consistency, schema, PrivacyUrl, and distinct non-placeholder SHA-256 digests."""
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

    for label, kind, text in (
        ("version", "version", ver_text),
        ("locale", "defaultLocale", loc_text),
        ("installer", "installer", ins_text),
    ):
        pkg_id = extract_field(text, "PackageIdentifier")
        if pkg_id != "danalec.ahk":
            errors.append(f"{label} PackageIdentifier mismatch: {pkg_id!r}")
        manifest_ver = extract_field(text, "ManifestVersion")
        if manifest_ver != EXPECTED_SCHEMA_VERSION:
            errors.append(
                f"{label} ManifestVersion {manifest_ver!r} != {EXPECTED_SCHEMA_VERSION!r}"
            )
        schema_url = f"https://aka.ms/winget-manifest.{kind}.{EXPECTED_SCHEMA_VERSION}.schema.json"
        if schema_url not in text:
            errors.append(f"{label} missing schema header {schema_url!r}")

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

    privacy_url = extract_field(loc_text, "PrivacyUrl")
    if privacy_url != EXPECTED_PRIVACY_URL:
        errors.append(f"PrivacyUrl mismatch: {privacy_url!r} != {EXPECTED_PRIVACY_URL!r}")
    if not (repo_root / "PRIVACY.md").is_file():
        errors.append(f"PRIVACY.md is missing from repository root: {repo_root / 'PRIVACY.md'}")

    release_notes = extract_field(loc_text, "ReleaseNotesUrl")
    expected_notes = f"https://github.com/danalec/ahk/releases/tag/v{version}"
    if release_notes != expected_notes:
        errors.append(f"ReleaseNotesUrl mismatch: {release_notes!r} != {expected_notes!r}")

    for key, expected_val in (
        ("InstallerType", "zip"),
        ("NestedInstallerType", "portable"),
        ("UpgradeBehavior", "uninstallPrevious"),
    ):
        actual_val = extract_field(ins_text, key)
        if actual_val != expected_val:
            errors.append(f"installer {key} mismatch: {actual_val!r} != {expected_val!r}")

    release_date = extract_field(ins_text, "ReleaseDate") or ""
    if not re.match(r"^\d{4}-\d{2}-\d{2}$", release_date):
        errors.append(f"invalid ReleaseDate format: {release_date!r}")

    entries = installer_entries(ins_text)
    expected_arches = list(ASSETS.keys())
    actual_arches = [arch for arch, _ in entries]
    if actual_arches != expected_arches:
        errors.append(f"installer architectures {actual_arches!r} != {expected_arches!r}")

    entry_map = dict(entries)
    shas: dict[str, str] = {}
    for arch, asset_tpl in ASSETS.items():
        block_text = entry_map.get(arch)
        if not block_text:
            errors.append(f"missing installer block for architecture {arch}")
            continue
        asset = asset_tpl.format(version=version)
        expected_url = f"https://github.com/danalec/ahk/releases/download/v{version}/{asset}"
        url = extract_field(block_text, "InstallerUrl")
        sha = extract_field(block_text, "InstallerSha256")
        rel_path = extract_field(block_text, "- RelativeFilePath") or extract_field(
            block_text, "RelativeFilePath"
        )
        alias = extract_field(block_text, "PortableCommandAlias")
        if url != expected_url:
            errors.append(f"{arch} InstallerUrl mismatch: {url!r} != {expected_url!r}")
        if not sha or not re.match(r"^[0-9A-F]{64}$", sha):
            errors.append(f"{arch} InstallerSha256 is not 64 uppercase hex chars: {sha!r}")
        elif len(set(sha)) == 1:
            errors.append(f"{arch} InstallerSha256 is a placeholder digest: {sha!r}")
        else:
            shas[arch] = sha
        expected_rel = NESTED_PATHS[arch].format(version=version)
        if rel_path != expected_rel:
            errors.append(
                f"{arch} NestedInstallerFiles RelativeFilePath mismatch: {rel_path!r} != {expected_rel!r}"
            )
        if alias != "ahk":
            errors.append(f"{arch} PortableCommandAlias mismatch: {alias!r} != 'ahk'")

    if "x64" in shas and "arm64" in shas and shas["x64"] == shas["arm64"]:
        errors.append(
            f"duplicate InstallerSha256 across x64 and arm64 ({shas['x64']}); "
            "winget validate rejects identical digests across architectures"
        )
    return errors


def run_self_test() -> int:
    """Deterministic offline self-test of WinGet manifest validation rules."""
    import tempfile

    valid_digests = {
        "ahk-v0.9.15-x86_64-windows.zip": "A1" * 32,
        "ahk-v0.9.15-aarch64-windows.zip": "B2" * 32,
    }
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp)
        (root / "PRIVACY.md").write_text("# Privacy\n", encoding="utf-8")
        out = root / ".winget"
        out.mkdir()
        for name, content in render_manifests("0.9.15", valid_digests, "2026-12-20").items():
            (out / name).write_text(content, encoding="utf-8")
        assert check_consistency(out, "0.9.15", repo_root=root) == []

        # Duplicate SHA-256 across x64 and arm64 must fail.
        dup = render_manifests(
            "0.9.15",
            {k: "A1" * 32 for k in valid_digests},
            "2026-12-20",
        )
        (out / "danalec.ahk.installer.yaml").write_text(
            dup["danalec.ahk.installer.yaml"], encoding="utf-8"
        )
        errs = check_consistency(out, "0.9.15", repo_root=root)
        assert any("duplicate InstallerSha256" in e for e in errs), errs

        # Uniform placeholder SHA-256 (0000... / FFFF...) must fail.
        ph = render_manifests(
            "0.9.15",
            {
                "ahk-v0.9.15-x86_64-windows.zip": "0" * 64,
                "ahk-v0.9.15-aarch64-windows.zip": "F" * 64,
            },
            "2026-12-20",
        )
        (out / "danalec.ahk.installer.yaml").write_text(
            ph["danalec.ahk.installer.yaml"], encoding="utf-8"
        )
        errs = check_consistency(out, "0.9.15", repo_root=root)
        assert sum("placeholder digest" in e for e in errs) == 2, errs

        # Missing PRIVACY.md must fail.
        for name, content in render_manifests("0.9.15", valid_digests, "2026-12-20").items():
            (out / name).write_text(content, encoding="utf-8")
        (root / "PRIVACY.md").unlink()
        errs = check_consistency(out, "0.9.15", repo_root=root)
        assert any("PRIVACY.md" in e for e in errs), errs

    print("winget.py self-test: ok")
    return 0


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
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="run deterministic offline self-tests for manifest validation rules",
    )
    args = parser.parse_args()
    if args.self_test:
        return run_self_test()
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
