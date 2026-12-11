# The packaging of ahk

The tree is published in four places, and each one installs the **prebuilt
archive of the release**, pinned to the SHA256 of the file it names. Nothing
here builds from the sources: the CI of the GitHub builds the five archives
(x86_64 and aarch64, Linux and macOS, and Windows) and smokes them, and the
packaging names those files.

| Where | The file | What it is |
|---|---|---|
| Nix | [`../flake.nix`](../flake.nix) | a flake with one package per platform, and a `checks.smoke` that runs the runner |
| Homebrew | [`../Formula/ahk.rb`](../Formula/ahk.rb) | the formula of the tap [`danalec/homebrew-ahk`](https://github.com/danalec/homebrew-ahk) |
| WinGet | [`../.winget/`](../.winget) | the three manifests of the package `danalec.ahk`, submitted to the winget-pkgs repository |
| Arch | [`aur/PKGBUILD`](aur/PKGBUILD) | the package of the AUR, `ahk` |

## The archives

The release of the version `0.3.2` carries one archive per platform, and the
SHA256SUMS beside them is the truth:

```
ahk-v0.3.2-x86_64-linux-gnu.tar.gz    ed40f96be2ef103697fec3fc3a92235b11ab8698297d03fef9fa734a4cd65efa
ahk-v0.3.2-aarch64-linux-gnu.tar.gz   8ed785a950a400b83b2d4bd29f0ce979fbf9a947d77227b891b650c15c66482c
ahk-v0.3.2-x86_64-macos.tar.gz        d5272fd0c47692d6dd6804bda021adf1e1750854a760eba75526216f036ab013
ahk-v0.3.2-aarch64-macos.tar.gz       bbcc93c98d386bb0519c0293f9b4c8dc739d9be716c3c4bdc74db35326133a7f
ahk-v0.3.2-x86_64-windows.zip         d28e7c7ceb57069afb7c7f5d314fec8478eb638bcd1218962bbc6df66deccfbc
```

The archive holds the runner (`ahk`, or `ahk.exe`), the `README.md` and the
`LICENSE`, under a directory named after the release. The archive of Linux holds
the icons of the theme as well (`share/icons/hicolor/<size>x<size>/apps/ahk.png`),
the entry of the menu (`share/applications/ahk.desktop`) and the helpers of the
window and of the tray (`helper/ahk-gui.py`, `helper/ahk-tray.py`), which the
runner looks for beside itself: the theme of a desktop is a set of PNGs, the
packaging installs them, and a packaging that installs the binary without the
`helper/` beside it installs a `Gui` that refuses.

## The packages of Linux

The two assets of Linux are packaged for the two families of the system, and
the packages are files of the release beside the archives: the `.deb` for
Debian, Ubuntu and Linux Mint, and the `.rpm` for Fedora, RHEL and its
rebuilds, and openSUSE. They are not pinned here because they are not a
download of a download: `scripts/release/pack-linux.sh` makes each one out of
the archive of its asset, and the workflow of the release runs it and installs
the result (`apt` on the runner and on a Debian, `dnf` on a Rocky Linux)
before the release is published. A package carries the binary, the helpers,
the icons and the entry of the menu of the archive, under the places of its
family -- `/usr/lib/ahk` for the deb, `/usr/libexec/ahk` for the rpm -- and
`/usr/bin/ahk` is a link to the binary. [linux-install.md](../docs/installs/linux-install.md) says
how to install them on Linux, step by step.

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
# Debian, Ubuntu, Linux Mint (the .deb of the release)
sudo apt install ./ahk-v0.9.1-x86_64-linux-gnu.deb

# Fedora, RHEL, Rocky, Alma (the .rpm of the release)
sudo dnf install ./ahk-v0.9.1-x86_64-linux-gnu.rpm

# Nix
nix run github:danalec/ahk

# Homebrew
brew tap danalec/ahk
brew install ahk

# WinGet
winget install danalec.ahk

# Arch
yay -S ahk
```

The runner reads the script on the standard input and writes the report on the
standard output:

```sh
echo 'MsgBox "hello"' | ahk
```
