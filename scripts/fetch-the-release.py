"""The binary of a release of AutoHotkey, fetched and checked.

    python scripts/fetch-the-release.py 2.0.33 [directory]

The upstream publishes a release with a zip inside it, and the page of the
release carries the digest of the file. This script fetches the zip,
checks the digest against the one the page publishes, unpacks it in the
directory that is asked for, and prints the path of the binary.

The directory of the measurement is the one that the other scripts of the
tree expect: `%TEMP%\\ahk-v2-measure-<version>` when none is named.

The digest is not a formality: the measurement of the tree is only worth
something when the binary that answers is the binary of the release, and
the page of the release is what says which file that is.

"""

import hashlib
import json
import pathlib
import shutil
import sys
import tempfile
import urllib.request

THE_RELEASES = "https://api.github.com/repos/AutoHotkey/AutoHotkey/releases/tags/v%s"
THE_ASSET = "AutoHotkey_%s.zip"


def the_release(version):
    with urllib.request.urlopen(THE_RELEASES % version) as answer:
        return json.load(answer)


def the_asset(release, version):
    """The zip of the release, and the digest that the page publishes."""
    wanted = THE_ASSET % version
    for asset in release.get("assets", []):
        if asset.get("name") == wanted:
            return asset
    raise SystemExit("the release has no asset named %s" % wanted)


def the_digest_of(path):
    digest = hashlib.sha256()
    with open(path, "rb") as file:
        for block in iter(lambda: file.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    version = sys.argv[1]
    if len(sys.argv) > 2:
        directory = pathlib.Path(sys.argv[2])
    else:
        directory = pathlib.Path(tempfile.gettempdir()) / ("ahk-v2-measure-" + version)

    release = the_release(version)
    asset = the_asset(release, version)
    published = (asset.get("digest") or "").removeprefix("sha256:").lower()
    if not published:
        print("the page of the release has no digest for the asset")
        return 2

    directory.mkdir(parents=True, exist_ok=True)
    archive = directory / ("the-release-" + version + ".zip")
    print("fetching %s" % asset["browser_download_url"])
    with urllib.request.urlopen(asset["browser_download_url"]) as answer:
        archive.write_bytes(answer.read())

    measured = the_digest_of(archive)
    if measured != published:
        print("the digest of the file is %s" % measured)
        print("the page of the release says %s" % published)
        print("the file is not the one of the release")
        return 1
    print("the digest is the one of the release: %s" % measured)

    import zipfile

    with zipfile.ZipFile(archive) as zip:
        zip.extractall(directory)
    archive.unlink()

    binaries = sorted(directory.rglob("AutoHotkey64.exe"))
    for binary in binaries:
        print(binary)
    if not binaries:
        print("the release has no AutoHotkey64.exe")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
