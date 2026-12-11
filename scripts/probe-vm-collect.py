"""The collector of the answers of the machine of the probes.

    python scripts/probe-vm-collect.py [--port 8000] [--dir target/probe-vm]

The machine of the probes is a Windows 7 in the Unraid, and the probes run
there inside: the windows and the menus of the machine appear on the
Windows 7 machine and not on the desktop of the one who uses the tree.

The answers come over HTTP, from the machine to here: its agent does a POST
with the text of each probe, and the collector writes it into a file. The
`run` file is the trigger: when it exists, the machine runs the probes again.

The collector is a Python file server with three routes:

| The route | What it does |
|---|---|
| `POST /result/<name>` | writes the answer of a probe and returns "ok" |
| `GET /run` | returns "run" when the `run` file exists, and "" when not |
| `POST /run` | creates the `run` file and returns "ok" |
| `GET /results` | returns all the answers, separated by a blank line |
"""

from __future__ import annotations

import argparse
import os
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
DEFAULT_DIR = REPO / "target" / "probe-vm"

# The names of the answers that the machine sends. The text of each one is
# what the probe writes in the standard output, and the last line is the
# verdict.
THE_RESULTS = (
    "probe-menu-named",
    "probe-menu-tray",
    "probe-qpv-menu-actions",
)


class TheCollector(BaseHTTPRequestHandler):
    """The routes of the collector."""

    server_version = "ahk-probe-collector/1"

    def the_folder(self) -> Path:
        return Path(self.server.folder)  # type: ignore[attr-defined]

    def the_answer(self, body: bytes, kind: str = "text/plain") -> None:
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self) -> None:  # noqa: N802
        folder = self.the_folder()
        if self.path == "/run":
            self.the_answer(b"run" if (folder / "run").exists() else b"")
            return
        if self.path == "/results":
            the_text = []
            for name in THE_RESULTS:
                the_file = folder / f"{name}.txt"
                if the_file.exists():
                    the_text.append(the_file.read_text(encoding="utf-8", errors="replace"))
            self.the_answer("\n".join(the_text).encode("utf-8"))
            return
        self.the_answer(b"the collector of the answers of the machine of the probes\n")

    def do_POST(self) -> None:  # noqa: N802
        folder = self.the_folder()
        length = int(self.headers.get("Content-Length", "0"))
        body = self.rfile.read(length) if length else b""
        if self.path == "/run":
            (folder / "run").write_text("run\n", encoding="utf-8")
            self.the_answer(b"ok")
            return
        if self.path.startswith("/result/"):
            name = self.path[len("/result/"):].strip("/")
            if not name or "/" in name or "\\" in name or name.startswith("."):
                self.send_error(400, "the name of the answer is not good")
                return
            folder.mkdir(parents=True, exist_ok=True)
            (folder / f"{name}.txt").write_bytes(body)
            self.the_answer(b"ok")
            return
        self.send_error(404, "there is no such route")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=8000)
    parser.add_argument("--dir", default=str(DEFAULT_DIR))
    parser.add_argument("--host", default="0.0.0.0")
    arguments = parser.parse_args()
    folder = Path(arguments.dir)
    folder.mkdir(parents=True, exist_ok=True)
    server = ThreadingHTTPServer((arguments.host, arguments.port), TheCollector)
    server.folder = str(folder)  # type: ignore[attr-defined]
    print("the collector of the answers is in %s:%d, and writes in %s"
          % (arguments.host, arguments.port, folder), flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
