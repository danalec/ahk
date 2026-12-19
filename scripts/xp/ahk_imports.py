"""The imports of a PE, as a line that can be compared with another one.

    python ahk_imports.py <binary> [<binary> ...]

The floor of a binary on an old Windows is its import table: what the
loader resolves before the first instruction. Two binaries of the same
source are the same on that floor when the two lines of here are the same.
"""

import hashlib
import sys

import pefile


def signature(path: str) -> str:
    pe = pefile.PE(path, fast_load=True)
    pe.parse_data_directories(
        directories=[
            pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_IMPORT"],
            pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT"],
        ]
    )
    static = []
    for entry in getattr(pe, "DIRECTORY_ENTRY_IMPORT", []):
        symbols = sorted(
            (symbol.name.decode() if symbol.name else "ord %d" % symbol.ordinal)
            for symbol in entry.imports
        )
        static.append((entry.dll.decode().lower(), symbols))
    delayed = [entry.dll.decode().lower() for entry in getattr(pe, "DIRECTORY_ENTRY_DELAY_IMPORT", [])]
    static.sort()

    total = sum(len(symbols) for _dll, symbols in static)
    print("%s" % path)
    print("  dlls: %d, symbols: %d, delay-loaded: %d" % (len(static), total, len(delayed)))
    print("  sha256: %s" % hashlib.sha256(open(path, "rb").read()).hexdigest()[:16])
    for dll, symbols in static:
        print("  %-38s %3d  %s" % (dll, len(symbols), " ".join(symbols[:6]) + (" ..." if len(symbols) > 6 else "")))
    if delayed:
        print("  delay-loaded: %s" % ", ".join(delayed))
    print()
    return "\n".join("%s|%s" % (dll, " ".join(symbols)) for dll, symbols in static)


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    signatures = []
    for path in sys.argv[1:]:
        signatures.append((path, signature(path)))
    if len(signatures) == 2:
        first, second = signatures[0][1], signatures[1][1]
        print("the two tables are the same: %s" % (first == second))
    return 0


if __name__ == "__main__":
    sys.exit(main())
