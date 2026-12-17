# Installing ahk

Prebuilt binaries and native packages are published on the
[Releases page](https://github.com/danalec/ahk/releases/latest) with per-file `.sha256`
checksums and a consolidated `SHA256SUMS`. Step-by-step guides translated into
thirteen languages live under [`docs/installs/`](installs/linux-install.md).

| OS | Quickest install | Step-by-step guide |
|---|---|---|
| **Windows** (x64, ARM64, 32-bit / XP) | `winget install danalec.ahk` / `scoop install alts/ahk` | [installs/windows-install.md](installs/windows-install.md) |
| **macOS** (Apple Silicon, Intel, Universal2) | `brew install danalec/ahk/ahk` | [installs/macos-install.md](installs/macos-install.md) |
| **Linux** (APT repo, `.deb`, `.rpm`, AUR, Nix) | Signed APT repo (`danalec.github.io/apt`) / `.deb` / `.rpm` / AUR / Nix | [installs/linux-install.md](installs/linux-install.md) |
| **FreeBSD** (native X11) | `pkg install … && cargo install ahk-cli` | [installs/freebsd-install.md](installs/freebsd-install.md) |

---

## Windows

### Winget (recommended)

```powershell
winget install danalec.ahk
# Later: winget upgrade danalec.ahk
```

### Scoop

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
# Later: scoop update ahk
```

### Portable ZIP archives

Download the archive for your architecture from [Releases](https://github.com/danalec/ahk/releases/latest):

- `ahk-v0.9.12-x86_64-windows.zip` — Windows 10 / 11 (64-bit, static CRT — no VC++ Redistributable required).
- `ahk-v0.9.12-aarch64-windows.zip` — Windows 11 on ARM (native ARM64, static CRT; `DllCall` currently refused until an ARM64 trampoline lands).
- `ahk-v0.9.12-i686-windows-xp.zip` — 32-bit Windows (XP SP3 through Windows 10 32-bit).
- `ahk-v0.9.12-x86_64-windows-xp.zip` — Windows XP x64 SP2 floor.

Optional `.ahk` file association on Windows:

```powershell
ahk --associate      # register .ahk files to open with this binary
ahk --unassociate    # remove the association
```

See [installs/windows-install.md](installs/windows-install.md) for checksum
verification, `PATH` setup, SmartScreen, and troubleshooting.

---

## macOS

### Homebrew (macOS 11.0+, Apple Silicon & Intel)

```sh
brew install danalec/ahk/ahk
# Later: brew upgrade ahk
```

### Release archives

Download the archive for your Mac from [Releases](https://github.com/danalec/ahk/releases/latest):

- `ahk-v0.9.12-universal2-macos.tar.gz` — single binary for both Apple Silicon and Intel Macs.
- `ahk-v0.9.12-aarch64-macos.tar.gz` — Apple Silicon (`arm64`, macOS 11.0+).
- `ahk-v0.9.12-x86_64-macos.tar.gz` — Intel (`x86_64`, macOS 10.13+).

Release binaries are not Apple Developer signed, so clear Gatekeeper quarantine
before running a manually downloaded binary:

```sh
xattr -dr com.apple.quarantine ahk
```

See [installs/macos-install.md](installs/macos-install.md) for checksum verification,
Accessibility / Input Monitoring permissions, and the PyObjC GUI helper.

---

## Linux

### Debian, Ubuntu & Linux Mint — Signed APT repository (recommended)

Supports `amd64` and `arm64` with automatic updates via [`danalec/apt`](https://github.com/danalec/apt):

```sh
curl -fsSL https://danalec.github.io/apt/key.gpg | sudo tee /usr/share/keyrings/danalec-apt.gpg >/dev/null
echo "deb [arch=$(dpkg --print-architecture) signed-by=/usr/share/keyrings/danalec-apt.gpg] https://danalec.github.io/apt stable main" | sudo tee /etc/apt/sources.list.d/danalec.list >/dev/null
sudo apt update && sudo apt install ahk
```

### Direct `.deb` & `.rpm` packages (`x86_64` and `aarch64`, glibc 2.31+)

```sh
# Debian, Ubuntu, Linux Mint
sudo apt install ./ahk-v0.9.12-x86_64-linux-gnu.deb

# Fedora, RHEL, Rocky Linux, AlmaLinux, CentOS Stream
sudo dnf install ./ahk-v0.9.12-x86_64-linux-gnu.rpm

# openSUSE Leap / Tumbleweed
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.12-x86_64-linux-gnu.rpm
```

(Replace `x86_64` with `aarch64` on ARM64 machines.)

### Arch Linux, Manjaro & EndeavourOS (AUR)

```sh
yay -S ahk                        # prebuilt binary
yay -S ahk-git                    # built from source with -C target-cpu=native
```

Optional runtime packages for GUI windows (`Gui`) and tray icons on Arch:

```sh
sudo pacman -S --needed python-gobject gtk3
```

### Nix

```sh
nix run github:danalec/ahk                # run directly
nix profile install github:danalec/ahk    # install to profile
nix build github:danalec/ahk#ahk-simd     # SIMD build (x86-64-v3 / neoverse-n1)
```

### Portable `.tar.gz` & GNOME Wayland extras

- When extracting `ahk-v0.9.12-<arch>-linux-gnu.tar.gz` manually, keep the bundled `helper/` folder (`ahk-gui.py`, `ahk-tray.py`) next to the `ahk` executable so `Gui` and tray icons work out of the box.
- On GNOME Shell Wayland, run `ahk --install-gnome-bridge` to install the optional window-management D-Bus bridge.

See [installs/linux-install.md](installs/linux-install.md) for architecture detection,
checksum verification, a click-by-click Linux Mint walkthrough, portable `.tar.gz`
instructions, and troubleshooting.

---

## FreeBSD

Install the Rust toolchain and X11 libraries, then build with Cargo:

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
cargo install ahk-cli
```

See [installs/freebsd-install.md](installs/freebsd-install.md) for optional GTK GUI
helpers and `procfs` setup.

---

## Verify checksums & build from source

Verify any release download against `SHA256SUMS` before installing:

```sh
curl -fsSLO https://github.com/danalec/ahk/releases/latest/download/SHA256SUMS
sha256sum --ignore-missing -c SHA256SUMS
```

Or install from crates.io / Nix, or build from a checkout with Rust `1.100+` (Rust 2024 edition):

```sh
cargo install ahk-cli                       # crates.io
nix build github:danalec/ahk#ahk-simd       # Nix, SIMD build

cargo build --workspace
cargo build --release -p ahk-cli            # binary at target/release/ahk
```

The core language crate also builds without `std` for bare-metal targets:

```sh
cargo build -p ahk --no-default-features --target thumbv7em-none-eabihf
```
