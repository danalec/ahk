#!/usr/bin/env python3
"""The gate of the translated documents of installs/, changes/ and design/.

    python scripts/check-docs-i18n.py

It exits 0 when every page of the three folders and of the twelve
translations is sound, and 1 when one is not. What it proves for each page:

* the switcher carries the thirteen languages;
* every in-page anchor (`](#x)`) names a heading of the same page, with the
  slug GitHub makes -- the punctuation is dropped, only the space is a hyphen;
* every relative link resolves to a file that is there;
* the page is UTF-8 without BOM and its line endings are CRLF.

Python 3 standard library only, no dependencies.
"""

import re
import sys
from pathlib import Path

FOLDERS = ("installs", "changes", "design")
LANGS = ("en", "es", "pt-BR", "fr", "it", "pl", "tr", "de", "ru", "ja", "zh", "zh-Hant", "ko")
NAMES = {
    "en": "English", "es": "Español", "pt-BR": "Português (Brasil)", "fr": "Français",
    "it": "Italiano", "pl": "Polski", "tr": "Türkçe", "de": "Deutsch", "ru": "Русский",
    "ja": "日本語", "zh": "中文（简体）", "zh-Hant": "繁體中文", "ko": "한국어",
}

LINK = re.compile(r"\]\(\s*<?([^)\s>]+)>?(\s+\"[^\"]*\")?\s*\)")
HEADING = re.compile(r"^#{1,6}\s+(.*)$")


def slug(text: str) -> str:
    """The anchor GitHub makes: the punctuation is dropped, the space is a hyphen.

    `scripts/gen-surface-docs.py` turns a dot into a hyphen, which is not what
    GitHub does: the English pages carry `## 1. Install dependencies` with the
    anchor `#1-install-dependencies`, so the dot is dropped here.
    """
    out = []
    for char in text.lower():
        if char.isalnum() or char in "-_":
            out.append(char)
        elif char == " ":
            out.append("-")
    return "".join(out)


def resolve(from_dir: str, target: str) -> str:
    parts = [p for p in from_dir.split("/") if p]
    for piece in target.split("/"):
        if piece in ("", "."):
            continue
        if piece == "..":
            if parts:
                parts.pop()
            continue
        parts.append(piece)
    return "/".join(parts)


def page_of(english: Path, lang: str) -> Path:
    return english if lang == "en" else english.parent / lang / english.name


def main() -> int:
    problems = []
    pages = 0
    for folder in FOLDERS:
        for english in sorted(Path("docs", folder).glob("*.md")):
            for lang in LANGS:
                page = page_of(english, lang)
                pages += 1
                where = page.as_posix()
                if not page.exists():
                    problems.append(f"{where}: missing")
                    continue
                raw = page.read_bytes()
                if raw.startswith(b"\xef\xbb\xbf"):
                    problems.append(f"{where}: has a BOM")
                if b"\r\n" not in raw:
                    problems.append(f"{where}: no CRLF")
                if b"\n" in raw.replace(b"\r\n", b""):
                    problems.append(f"{where}: has a bare LF")
                try:
                    text = raw.decode("utf-8")
                except UnicodeDecodeError as error:
                    problems.append(f"{where}: not UTF-8 ({error})")
                    continue

                here = page.parent.as_posix()
                for other in LANGS:
                    if "[%s](" % NAMES[other] not in text:
                        problems.append(f"{where}: the switcher lacks {other}")
                anchors = set()
                for line in text.splitlines():
                    match = HEADING.match(line)
                    if match:
                        anchors.add(slug(match.group(1)))
                for match in LINK.finditer(text):
                    target = match.group(1)
                    if target.startswith("#"):
                        if target[1:] not in anchors:
                            problems.append(f"{where}: anchor not found: {target}")
                        continue
                    if "://" in target or target.startswith("mailto:"):
                        continue
                    body = target.split("#", 1)[0]
                    if not body:
                        continue
                    if not Path(resolve(here, body)).exists():
                        problems.append(f"{where}: broken link: {target}")
    print(f"{pages} pages checked, {len(problems)} problems")
    for problem in problems[:40]:
        print("  " + problem)
    if len(problems) > 40:
        print(f"  ... and {len(problems) - 40} more")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
