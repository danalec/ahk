"""Cut the patterns of QPV out of the script, to probe them.

    python scripts/extract-qpv-code.py --out target/tmp/qpvprobe2

The patterns of the files of QPV are long: the one of the files that the
viewer opens is an alternation of the extensions that it reads.  The probe
of them is in `probe-patterns.ahk`.
"""

from __future__ import annotations

import argparse
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
QPV = REPO / "target" / "tmp" / "qpvprobe" / "qpv" / "quick-picto-viewer.ahk"
QPV_REPO = Path(r"C:\Users\danalec\Documents\src\Quick-Picto-Viewer")


def the_lines(path: Path) -> list[str]:
    return path.read_text(encoding="utf-8", errors="replace").splitlines()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="target/tmp/qpvprobe2")
    parser.add_argument("--qpv", default=str(QPV))
    args = parser.parse_args()

    source = Path(args.qpv)
    if not source.exists():
        source = QPV_REPO / "quick-picto-viewer.ahk"
    if not source.exists():
        raise SystemExit("the script of QPV is not here")
    lines = the_lines(source)
    out = REPO / args.out
    out.mkdir(parents=True, exist_ok=True)

    wanted = ("RegExAllFilesPattern :=", "RegExFilesPattern :=")
    found = []
    for number, line in enumerate(lines, start=1):
        for name in wanted:
            if name in line:
                found.append((number, line.strip()))
    if len(found) < 2:
        raise SystemExit("the patterns are not in the script")

    body = "\n".join(line for _, line in found)
    (out / "qpv-patterns.ahk.inc").write_text(body + "\n", encoding="utf-8")
    print("the patterns: %s" % (out / "qpv-patterns.ahk.inc"))
    for number, line in found:
        print("  line %d: %s" % (number, line[:120]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
