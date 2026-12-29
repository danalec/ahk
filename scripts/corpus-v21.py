#!/usr/bin/env python3
"""The v2.1 of the corpus: what the tree carries that the v2.0.33 does not.

    python scripts/corpus-check.py --dialect v2.1 \
        --out docs/corpus/AHv2_Finetune.check.v21.json
    python scripts/corpus-v21.py

The corpus is checked twice: once at the v2 and once at the v2.1 of the tree,
both times against the official v2.0.33. This script joins the two answers
and the manifest, and measures:

- the scripts that the v2.1 loads and the v2 does not -- the ones the newer
  dialect of the tree carries;
- the scripts that the v2 loads and the v2.1 refuses -- a change of dialect
  must not take a script away;
- the scripts that the reference loads and the v2.1 refuses -- the gaps of
  the v2.1, if there are any.

Nothing is executed: the two inputs are `check` answers, a parse each.
"""

import argparse
import collections
import json
import pathlib
import sys

REPO = pathlib.Path(__file__).resolve().parent.parent
DOCS = REPO / "docs" / "corpus"


def read_json(path):
    with path.open(encoding="utf-8") as handle:
        return json.load(handle)


def read_manifest(path):
    with path.open(encoding="utf-8") as handle:
        return {row["file"]: row for row in
                (json.loads(line) for line in handle if line.strip())}


def first_line(error):
    lines = (error or "").splitlines()
    return lines[0].strip() if lines else ""


def analyse(v2, v21, manifest):
    by_file_v21 = {row["file"]: row for row in v21["rows"]}
    rows = []
    for row in v2["rows"]:
        other = by_file_v21.get(row["file"])
        if other is None:
            raise ValueError("the v2.1 run has no row for %s" % row["file"])
        meta = manifest.get(row["file"], {})
        rows.append({
            "file": row["file"],
            "category": meta.get("category"),
            "requires": meta.get("requires"),
            "lines": meta.get("lines"),
            "reference_ok": row["reference_ok"],
            "reference_reason": row["reference_reason"],
            "reference_error": first_line(row["reference_error"]),
            "v2_ok": row["tree_ok"],
            "v2_error": first_line(row["tree_error"]),
            "v21_ok": other["tree_ok"],
            "v21_error": first_line(other["tree_error"]),
        })

    counts = {
        "scripts": len(rows),
        "both_load": sum(r["v2_ok"] and r["v21_ok"] for r in rows),
        "both_refuse": sum(not r["v2_ok"] and not r["v21_ok"] for r in rows),
        "v2_only": sum(r["v2_ok"] and not r["v21_ok"] for r in rows),
        "v21_only": sum(not r["v2_ok"] and r["v21_ok"] for r in rows),
        "ref_loads_v21_refuses": sum(r["reference_ok"] and not r["v21_ok"] for r in rows),
    }
    carried = [r for r in rows if not r["v2_ok"] and r["v21_ok"]]
    by_reason = collections.Counter(r["reference_reason"] or "none" for r in carried)
    by_requires = collections.Counter(r["requires"] or "none" for r in carried)
    by_category = collections.Counter(r["category"] or "none" for r in carried)
    return {
        "v2": {k: v for k, v in v2.items() if k != "rows"},
        "v21": {k: v for k, v in v21.items() if k != "rows"},
        "counts": counts,
        "carried_by_reference_reason": dict(by_reason.most_common()),
        "carried_by_requires": dict(by_requires.most_common()),
        "carried_by_category": dict(by_category.most_common()),
        "rows": rows,
    }


def report(document):
    counts = document["counts"]
    print("=" * 78)
    print("The v2.1 of the corpus against the v2 and the v2.0.33")
    print("=" * 78)
    print("scripts:                          %d" % counts["scripts"])
    print("both dialects of the tree load:   %d" % counts["both_load"])
    print("both dialects of the tree refuse: %d" % counts["both_refuse"])
    print("v2 loads, v2.1 refuses:           %d" % counts["v2_only"])
    print("v2 refuses, v2.1 loads:           %d" % counts["v21_only"])
    print("reference loads, v2.1 refuses:    %d" % counts["ref_loads_v21_refuses"])
    print()
    for name, key in (("the reason of the reference", "carried_by_reference_reason"),
                      ("the version of #Requires", "carried_by_requires"),
                      ("the category", "carried_by_category")):
        print("%s, among the carried:" % name)
        for label, count in document[key].items():
            print("  %-24s %5d" % (label, count))
        print()
    anomalies = [r for r in document["rows"] if r["reference_ok"] and not r["v21_ok"]]
    if anomalies:
        print("the gaps of the v2.1 (the reference loads, the v2.1 refuses):")
        for row in anomalies[:40]:
            print("  %-50s %s" % (row["file"], row["v21_error"][:80]))
        print()
    regressions = [r for r in document["rows"] if r["v2_ok"] and not r["v21_ok"]]
    if regressions:
        print("the scripts that the v2.1 takes away from the v2:")
        for row in regressions[:40]:
            print("  %-50s %s" % (row["file"], row["v21_error"][:80]))
        print()


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--v2", type=pathlib.Path, default=DOCS / "AHv2_Finetune.check.json")
    parser.add_argument("--v21", type=pathlib.Path,
                        default=DOCS / "AHv2_Finetune.check.v21.json")
    parser.add_argument("--manifest", type=pathlib.Path,
                        default=DOCS / "AHv2_Finetune.manifest.jsonl")
    parser.add_argument("--out", type=pathlib.Path,
                        default=DOCS / "AHv2_Finetune.v21.json")
    args = parser.parse_args(argv)

    document = analyse(read_json(args.v2), read_json(args.v21),
                       read_manifest(args.manifest))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("w", encoding="utf-8", newline="\n") as handle:
        json.dump(document, handle, ensure_ascii=False, indent=1)
        handle.write("\n")
    report(document)
    print("written: %s" % args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
