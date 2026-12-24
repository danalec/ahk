"""The gate of the probes that run on the machine of the Unraid.

    python scripts/probe-vm-gate.py [--host 192.168.0.45] [--timeout 900]

The machine of the probes is a Windows 7 in the Unraid: the probes run
there inside and the windows and the menus appear there, and not on the
desktop of the one who uses the tree. The answers come over HTTP, and the
collector writes them into a file.

The gate asks the collector for a new run, waits for the answers and reads
the verdict of each probe: the gate is green when every probe answered and
none of them found a difference.
"""

from __future__ import annotations

import argparse
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent

# The line that the probe writes at the end, with the number of cases that
# differ.
THE_VERDICT = re.compile(r"the cases that are different:\s+(\d+) of (\d+)")

# The probes that the machine runs, and the file of each answer.
THE_RESULTS = (
    "probe-menu-named",
    "probe-menu-tray",
    "probe-qpv-menu-actions",
)


def the_request(url: str, data: bytes | None = None) -> str:
    request = urllib.request.Request(url, data=data, method="POST" if data is not None else "GET")
    with urllib.request.urlopen(request, timeout=30) as answer:
        return answer.read().decode("utf-8", errors="replace")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host", default="192.168.0.45")
    parser.add_argument("--port", type=int, default=8000)
    parser.add_argument("--timeout", type=float, default=900.0)
    arguments = parser.parse_args()
    base = "http://%s:%d" % (arguments.host, arguments.port)

    print("asking the collector for a run in %s" % base)
    try:
        the_request(base + "/run", b"run")
    except urllib.error.URLError as reason:
        print("the collector did not answer: %s" % reason, file=sys.stderr)
        return 2

    folder = REPO / "target" / "probe-vm"
    start = time.time()
    while time.time() - start < arguments.timeout:
        time.sleep(15)
        answers = {}
        for name in THE_RESULTS:
            the_file = folder / f"{name}.txt"
            if not the_file.exists():
                break
            answers[name] = the_file.read_text(encoding="utf-8", errors="replace")
        else:
            break
    else:
        print("the answers did not arrive in %d seconds" % arguments.timeout, file=sys.stderr)
        return 2

    bad = 0
    for name, text in sorted(answers.items()):
        the_match = THE_VERDICT.search(text)
        if not the_match:
            print("%s: there is no verdict in the answer" % name, file=sys.stderr)
            bad += 1
            continue
        different, total = int(the_match.group(1)), int(the_match.group(2))
        print("%s: %d de %d casos differem" % (name, different, total))
        if different:
            bad += 1
    if bad:
        print("the gate is red", file=sys.stderr)
        return 1
    print("the gate is green")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
