#!/usr/bin/env python3
"""Ask the official v2.0.33 about a script, through its MCP.

    python scripts/ask-the-official.py <the official> <the script> [check|run]

The MCP of the official has the tools `check` (the load of the script and
its refusal, as text) and `run` (the run of it, with the output and the
errors). The tree is not the judge of itself, and the official that is
installed shows a dialog for the refusal of the load: the MCP is the way
to read the words of it.

The headless build of the official is the one that answers: it is the
vanilla v2.0.33 with the patch that answers the errors as text.
"""

import importlib.util
import pathlib
import sys


def the_mcp_class():
    """The client of the MCP that `scripts/pairs-check.py` carries."""
    here = pathlib.Path(__file__).resolve().parent
    spec = importlib.util.spec_from_file_location("pairs_check", here / "pairs-check.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.Mcp


def the_answer(server, tool, source):
    """The answer of the official: the text of it."""
    server.next_id += 1
    request = {
        "jsonrpc": "2.0",
        "id": server.next_id,
        "method": "tools/call",
        "params": {"name": tool, "arguments": {"source": source, "dialect": "v2"}},
    }
    import json

    server.process.stdin.write((json.dumps(request) + "\n").encode("utf-8"))
    server.process.stdin.flush()
    line = server.answers.get(timeout=server.timeout)
    if line is None:
        return "the official closed the pipe"
    answer = json.loads(line.decode("utf-8", "replace"))
    content = answer.get("result", {}).get("content", [])
    if not content:
        return json.dumps(answer)[:400]
    return content[0].get("text", "")


def main() -> int:
    if len(sys.argv) < 3:
        print(__doc__)
        return 2
    official = pathlib.Path(sys.argv[1])
    script = pathlib.Path(sys.argv[2])
    tool = sys.argv[3] if len(sys.argv) > 3 else "check"
    source = script.read_text(encoding="utf-8", errors="replace")
    client = the_mcp_class()
    server = client([str(official), "--mcp"], "the official", timeout=60.0)
    try:
        print(the_answer(server, tool, source))
    finally:
        server.stop()
    return 0


if __name__ == "__main__":
    sys.exit(main())
