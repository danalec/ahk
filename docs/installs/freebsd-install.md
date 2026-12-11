# Installing ahk on FreeBSD

| [English](freebsd-install.md) | [Español](es/freebsd-install.md) | [Português (Brasil)](pt-BR/freebsd-install.md) | [Français](fr/freebsd-install.md) | [Italiano](it/freebsd-install.md) | [Polski](pl/freebsd-install.md) | [Türkçe](tr/freebsd-install.md) | [Deutsch](de/freebsd-install.md) | [Русский](ru/freebsd-install.md) | [日本語](ja/freebsd-install.md) | [中文（简体）](zh/freebsd-install.md) | [繁體中文](zh-Hant/freebsd-install.md) | [한국어](ko/freebsd-install.md) |

Language: English


> **Related pages:** [FreeBSD platform guide](../platforms/freebsd.md) · [Platforms portal](../platforms.md) · [macOS & FreeBSD audit](../freebsd-macos-audit.md) · Other OSes: [Windows](windows-install.md) · [macOS](macos-install.md) · [Linux](linux-install.md)

Welcome! `ahk` runs natively on FreeBSD using the X11 backend. Prebuilt release archives are not published for FreeBSD yet, so Cargo builds it cleanly from source in a single step once the X11 runtime libraries are installed.

> **Fastest way to install:** Copy this into your FreeBSD shell:
>
> ```sh
> sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon && cargo install ahk-cli
> ```
>
> Setting up an AI coding assistant? Run `ahk --mcp-config all` right after installing to configure Claude, Cursor, Antigravity, VS Code, or Codex in one step.

- [1. Install dependencies](#1-install-dependencies)
- [2. Install ahk](#2-install-ahk)
- [3. Optional: mount procfs for process memory](#3-optional-mount-procfs-for-process-memory)
- [4. Check that it works](#4-check-that-it-works)
- [Update and remove](#update-and-remove)
- [What works on FreeBSD](#what-works-on-freebsd)

---

## 1. Install dependencies

Install the Rust toolchain and the X11 runtime libraries that the desktop
backend loads dynamically at runtime:

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
```

If your scripts open `Gui` windows or tray icons via the GTK helper, also
install Python and GTK 3 bindings:

```sh
sudo pkg install python3 py311-gobject3 gtk3
```

(Adjust the `py311-` prefix if your FreeBSD package branch uses a newer
default Python version.)

---

## 2. Install ahk

### From crates.io

```sh
cargo install ahk-cli
```

Ensure `~/.cargo/bin` is in your `PATH`.

### From a git checkout

```sh
git clone https://github.com/danalec/ahk.git
cd ahk
cargo build --release --locked -p ahk-cli
```

The binary is built at `target/release/ahk`. Copy it alongside the `helper/`
directory (`crates/ahk-box/helper/`) if you plan to use the GTK GUI/tray
helpers:

```sh
mkdir -p ~/.local/opt/ahk/helper ~/.local/bin
cp target/release/ahk ~/.local/opt/ahk/ahk
cp crates/ahk-box/helper/ahk-gui.py crates/ahk-box/helper/ahk-tray.py ~/.local/opt/ahk/helper/
ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
```

---

## 3. Optional: mount procfs for process memory

Scripts that read process memory via `/proc/self/mem` require `procfs` to be
mounted:

```sh
sudo mount -t procfs proc /proc
```

To persist across reboots, add to `/etc/fstab`:

```text
proc /proc procfs rw 0 0
```

---

## 4. Check that it works

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

The first line prints the surface summary count; the second executes a
one-line v2 script and prints the JSON report containing `"output":["hello"]`.

---

## Update and remove

- **Cargo:** `cargo install ahk-cli --force` / `cargo uninstall ahk-cli`
- **Manual install:** rebuild and replace `~/.local/opt/ahk/ahk`, or run
  `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## What works on FreeBSD

FreeBSD uses the native X11 backend:

- XTEST keyboard and pointer input
- `XGrabKey` root-window hotkeys
- Xlib window listing, activation, geometry, styles, and messaging
- RandR 1.4/1.5 monitor enumeration and `XGetImage` screen capture
- Native `dlopen`/`dlsym` (`DllCall`)
- `/proc/self/mem` when `procfs` is mounted

See [platforms.md](../platforms.md), [freebsd-macos-audit.md](../freebsd-macos-audit.md),
and [capabilities.md](../capabilities.md) for the full host-by-host breakdown.
