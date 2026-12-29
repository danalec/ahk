"""Where the sibling repositories are.

The corpus, the upstream pairs and the reference build live next to this
repository, in the same workspace:

    <workspace>/ahk                         this tree
    <workspace>/AHKv2_Finetune              the corpus of the finetune
    <workspace>/AHK-v2-script-converter     the pairs of the upstream
    <workspace>/ahk-v2-headless             the official v2 build, patched to answer errors as text

An older checkout keeps them one level higher, under `src`; that location is
the fallback. An environment variable always wins:

    AHK_CORPUS      the folder of the AHK v2 examples
    AHK_UPSTREAM    the root of the upstream converter
    AHK_V2          the binary of the v2 oracle (see `reference_binaries`)

Nothing here writes to those repositories: they are read-only inputs of the
measurements.
"""

import os
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
REPO = SCRIPTS.parent
WORKSPACE = REPO.parent
OLD_WORKSPACE = Path(r"C:\Users\danalec\Documents\src")


def sibling(name, relative, env):
    """The path of a sibling repository, with an environment override."""
    said = os.environ.get(env)
    if said:
        return Path(said)
    here = WORKSPACE / name / relative
    if here.exists():
        return here
    old = OLD_WORKSPACE / name / relative
    if old.exists():
        return old
    # This tree may be a worktree of the repository, and the siblings of the
    # repository are then above the directory of the worktrees and not beside
    # it: `WORKSPACE` is `<workspace>/.worktrees` and the release of the fork
    # is not there. The walk goes up from the scripts until a directory that
    # has the sibling, and it runs only when the two places above answered
    # nothing -- so a path that exists today is the path returned today, and
    # a worktree stops asking for an `AHK_*` override that has no reason.
    for base in SCRIPTS.parents:
        candidate = base / name / relative
        if candidate.exists():
            return candidate
    return here


def corpus():
    """The folder of the 1745 scripts of the finetune."""
    return sibling("AHKv2_Finetune", "data/raw_scripts/AHK_v2_Examples", "AHK_CORPUS")


def finetune():
    """The root of the finetune repository."""
    return sibling("AHKv2_Finetune", "", "AHK_FINETUNE")


def upstream():
    """The root of the v1-to-v2 script converter of the upstream."""
    return sibling("AHK-v2-script-converter", "", "AHK_UPSTREAM")


def headless():
    """The binary of the official v2 patched to answer errors as text."""
    return sibling("ahk-v2-headless", "bin/AutoHotkey64.exe", "AHK_V2")
