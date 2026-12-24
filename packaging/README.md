# The packaging of ahk

`ahk` distributes **prebuilt release binaries** from
[GitHub Releases](https://github.com/danalec/ahk/releases/latest) along with
downstream package-manager manifests, pinned to each release's `SHA256SUMS`
(except Cargo/`crates.io` and `ahk-git`, which build from source).

| Channel | File / Repo | Notes |
|---|---|---|
| Nix | [`../flake.nix`](../flake.nix) | Flake packages per platform, `ahk-simd`, and `checks.smoke` |
| Homebrew | [`../Formula/ahk.rb`](../Formula/ahk.rb) | Formula for tap [`danalec/homebrew-ahk`](https://github.com/danalec/homebrew-ahk) (macOS ARM64 & Intel) |
| WinGet | [`../.winget/`](../.winget) | Manifests for `danalec.ahk`, updated from `SHA256SUMS` by `scripts/release/winget.py` |
| Scoop | [`danalec/scoop-alts`](https://github.com/danalec/scoop-alts) | Bucket manifest `bucket/ahk.json` (`x86_64` Windows portable zip) |
| APT repo | [`danalec/apt`](https://github.com/danalec/apt) | Signed Debian/Ubuntu/Mint repository (`amd64` & `arm64`) |
| Arch AUR | [`aur/PKGBUILD`](aur/PKGBUILD), [`aur-git/PKGBUILD`](aur-git/PKGBUILD) | Prebuilt `ahk` binary package and source-built `ahk-git` |
| crates.io | `Cargo.toml` / `crates/*` | `ahk-cli` (`cargo install ahk-cli`), `ahk` (`#![no_std]` core), `ahk-box`, `ahk-dll` |

## Release archives & checksums

Each tag release `v<version>` (currently `0.9.17`; see
[`../Cargo.toml`](../Cargo.toml)) publishes 9 standalone archives, 4 native
Linux distro packages, per-file `.sha256` checksums, and a combined
[`SHA256SUMS`](https://github.com/danalec/ahk/releases/latest/download/SHA256SUMS):

| Platform | Asset name (`v0.9.17`) | Notes |
|---|---|---|
| Windows x64 (10 / 11) | `ahk-v0.9.17-x86_64-windows.zip` | Static CRT — no VC++ Redistributable required |
| Windows ARM64 | `ahk-v0.9.17-aarch64-windows.zip` | Native ARM64 (`DllCall` currently refused until ARM64 trampoline lands) |
| Windows 32-bit / XP SP3 | `ahk-v0.9.17-i686-windows-xp.zip` | MinGW XP SP3 floor build (`scripts/xp/release.ps1`) |
| Windows XP x64 SP2 | `ahk-v0.9.17-x86_64-windows-xp.zip` | MinGW XP x64 SP2 floor build |
| macOS Universal2 | `ahk-v0.9.17-universal2-macos.tar.gz` | Single fat binary for Apple Silicon & Intel |
| macOS Apple Silicon | `ahk-v0.9.17-aarch64-macos.tar.gz` | `arm64` (macOS 11.0+) |
| macOS Intel | `ahk-v0.9.17-x86_64-macos.tar.gz` | `x86_64` (macOS 10.13+) |
| Linux x64 (`glibc 2.31+`) | `ahk-v0.9.17-x86_64-linux-gnu.tar.gz`, `.deb`, `.rpm` | Built on `bullseye`; includes `helper/` & desktop integration |
| Linux ARM64 (`glibc 2.31+`) | `ahk-v0.9.17-aarch64-linux-gnu.tar.gz`, `.deb`, `.rpm` | Built on `bullseye`; includes `helper/` & desktop integration |

Verify any downloaded asset against the release `SHA256SUMS` file rather than
hardcoded hashes in docs:

```sh
sha256sum --ignore-missing -c SHA256SUMS
```

Archive contents:

- **Windows `.zip`**: `ahk.exe`, `README.md`, `LICENSE`, `LICENSE-COMMERCIAL`, and `tools/` (`bar.ahk`, `spy.ahk`).
- **macOS `.tar.gz`**: `ahk`, `README.md`, `LICENSE`, `LICENSE-COMMERCIAL`, and `helper/ahk-gui-mac.py`.
- **Linux `.tar.gz`**: `ahk`, `README.md`, `LICENSE`, `LICENSE-COMMERCIAL`, desktop icons (`share/icons/hicolor/<size>x<size>/apps/ahk.png`), desktop entry (`share/applications/ahk.desktop`), and helpers (`helper/ahk-gui.py`, `helper/ahk-tray.py`).

## Linux `.deb`, `.rpm`, and helper discovery

`scripts/release/pack-linux.sh` builds `ahk-v<version>-<arch>-linux-gnu.deb`
(Debian, Ubuntu, Linux Mint) and `ahk-v<version>-<arch>-linux-gnu.rpm`
(Fedora, RHEL/Alma/Rocky, openSUSE) directly from the tested Linux release
`.tar.gz` archives and verifies them in clean `apt`/`dnf` containers before
publishing.

A package installs the binary, GTK3/tray helpers, desktop icons, and `.desktop`
menu entry under `/usr/lib/ahk` (`.deb` / AUR) or `/usr/libexec/ahk` (`.rpm`)
with a `/usr/bin/ahk` symlink. `the_helper_of_the_window` and
`the_helper_of_the_tray` in `crates/ahk-box/src/desktop.rs` search `helper/`
next to the executable as well as `<prefix>/lib/ahk/helper`,
`<prefix>/libexec/ahk/helper`, `<prefix>/share/ahk/helper`,
`/usr/lib/ahk/helper`, `/usr/libexec/ahk/helper`, `/usr/local/lib/ahk/helper`,
and `/usr/share/ahk/helper`. See
[`../docs/installs/linux-install.md`](../docs/installs/linux-install.md) for
distro-by-distro steps.

## The icons

The icon of the tree is one drawing, and every resource of it comes from that
drawing (`resources/icon.svg`):

| Where | The file | What it is |
|---|---|---|
| The drawing | `../resources/icon.svg` | The drawing of the icon: the bars of the AHK logo, in a box of 200 by 200. |
| Windows | `../resources/icon.ico` | The icon of the binary: the build of the runner compiles it as a resource and the link puts it in the exe. |
| Linux | `../resources/icons/hicolor/<size>x<size>/apps/ahk.png` | The icons of the theme of the desktop: 16, 24, 32, 48, 64, 128, 256 and 512. |
| Linux | `../resources/icons/hicolor/scalable/apps/ahk.svg` | The scalable icon of the theme: the drawing itself, and the theme scales it. |
| Linux | `../resources/desktop/ahk.desktop` | The entry of the menu: it names the icon of the theme (`Icon=ahk`) and runs the script that the file of the mouse carries. |

The resources come out of the drawing: the instrument is
[`../resources/icons-from-the-svg.py`](../resources/icons-from-the-svg.py), and
`--check` says when the resources of the tree are not the ones the drawing
gives. The drawing is rasterized by the instrument: the shapes of it are
polygons, and every shape is filled with a scanline that samples each pixel
four times by four, so the edge of the shape has the anti-aliasing of a real
renderer.

## Installing

```sh
# Debian, Ubuntu, Linux Mint (release .deb or signed APT repo)
sudo apt install ./ahk-v0.9.17-x86_64-linux-gnu.deb

# Fedora, RHEL, Rocky, Alma (release .rpm)
sudo dnf install ./ahk-v0.9.17-x86_64-linux-gnu.rpm

# Arch Linux (AUR)
yay -S ahk

# Nix
nix run github:danalec/ahk

# macOS Homebrew
brew install danalec/ahk/ahk

# Windows (WinGet / Scoop)
winget install danalec.ahk
scoop bucket add alts https://github.com/danalec/scoop-alts && scoop install alts/ahk

# FreeBSD (native X11)
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
cargo install ahk-cli
```

See [`../docs/install.md`](../docs/install.md) for full APT repository setup,
checksum verification, Windows XP builds, macOS Gatekeeper quarantine notes,
and optional Linux GUI/tray dependencies.

The runner reads the script on the standard input and writes the report on the
standard output:

```sh
echo 'MsgBox "hello"' | ahk --auto-ok
```
