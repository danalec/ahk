# Installing ahk on macOS

| [English](macos-install.md) | [Español](es/macos-install.md) | [Português (Brasil)](pt-BR/macos-install.md) | [Français](fr/macos-install.md) | [Italiano](it/macos-install.md) | [Polski](pl/macos-install.md) | [Türkçe](tr/macos-install.md) | [Deutsch](de/macos-install.md) | [Русский](ru/macos-install.md) | [日本語](ja/macos-install.md) | [中文（简体）](zh/macos-install.md) | [繁體中文](zh-Hant/macos-install.md) | [한국어](ko/macos-install.md) |

Language: English


> **Related pages:** [macOS platform guide](../platforms/macos.md) · [Platforms portal](../platforms.md) · [macOS & FreeBSD audit](../freebsd-macos-audit.md) · Other OSes: [Windows](windows-install.md) · [Linux](linux-install.md) · [FreeBSD](freebsd-install.md)

Welcome! You can install `ahk` natively on any modern Mac (Apple Silicon `aarch64`, Intel `x86_64`, or universal2) in just one command.

> **Fastest way to install:** Copy this into Terminal:
>
> ```sh
> brew install danalec/ahk/ahk
> ```
>
> Setting up an AI coding assistant? Run `ahk --mcp-config all` right after installing to configure Claude, Cursor, Antigravity, VS Code, or Codex in one step.

Prefer a standalone tarball without Homebrew? Jump straight to [Option 2: Release archive](#option-2-release-archive) below.

- [Which release file to choose](#which-release-file-to-choose)
- [Option 1: Homebrew](#option-1-homebrew)
- [Option 2: Release archive](#option-2-release-archive)
- [Permissions for desktop automation](#permissions-for-desktop-automation)
- [Optional: GUI helper (PyObjC)](#optional-gui-helper-pyobjc)
- [Check that it works](#check-that-it-works)
- [Update and remove](#update-and-remove)
- [When something goes wrong](#when-something-goes-wrong)

---

## Which release file to choose

Check your architecture in Terminal:

```sh
uname -m    # arm64 (Apple Silicon) or x86_64 (Intel)
```

Download the matching archive (and its `.sha256` checksum) from the
[latest release](https://github.com/danalec/ahk/releases/latest):

| Your Mac | Release archive | Minimum macOS |
|---|---|---|
| Any Mac (Apple Silicon or Intel) | `ahk-v0.9.13-universal2-macos.tar.gz` | 11.0 (Apple Silicon) / 10.13 (Intel) |
| Apple Silicon (`arm64`: M1/M2/M3/M4) | `ahk-v0.9.13-aarch64-macos.tar.gz` | macOS 11.0 (Big Sur) |
| Intel (`x86_64`) | `ahk-v0.9.13-x86_64-macos.tar.gz` | macOS 10.13 (High Sierra) |

`0.9.13` is the version of the release this page was written against; replace
it with the newer version number on later releases.

---

## Option 1: Homebrew

```sh
brew install danalec/ahk/ahk
```

To upgrade later: `brew upgrade ahk`.
To uninstall: `brew uninstall ahk`.

---

## Option 2: Release archive

1. **Download the archive and checksum** (example using `universal2`, which
   runs natively on both Apple Silicon and Intel Macs):

   ```sh
   VER=0.9.13
   FILE="ahk-v${VER}-universal2-macos.tar.gz"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}.sha256"
   ```

2. **Verify the checksum**:

   ```sh
   shasum -a 256 -c "${FILE}.sha256"
   ```

   The output must end with `: OK`.

3. **Extract and install into your `PATH`**:

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf "${FILE}" -C ~/.local/opt/ahk --strip-components=1
   ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
   ```

4. **Remove Gatekeeper quarantine.** Release binaries are not signed with an
   Apple Developer ID, so macOS quarantines downloaded files until you clear
   the extended attribute:

   ```sh
   xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk
   ```

5. **Ensure `~/.local/bin` is in your `PATH`** (for `zsh`, the default macOS
   shell):

   ```sh
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   source ~/.zshrc
   ```

---

## Permissions for desktop automation

Running pure scripts (files, math, text, JSON, regex) needs no extra
permissions. Scripts that send keys/clicks, register global hotkeys or
hotstrings, run `InputHook`, or inspect/move windows of other applications
require macOS privacy grants for the terminal app running `ahk` (Terminal,
iTerm2, WezTerm, etc.):

1. **System Settings → Privacy & Security → Accessibility**: enable your
   terminal app (required for `Send`, `Click`, `WinMove`, `WinActivate`,
   `ControlGet*`, and `AXUIElement` window inspection).
2. **System Settings → Privacy & Security → Input Monitoring**: enable your
   terminal app (required for `CGEventTap` hotstrings and live `InputHook`).
3. **System Settings → Privacy & Security → Screen & System Audio Recording**:
   enable your terminal app if your script uses `PixelGetColor`, `PixelSearch`,
   or `ImageSearch`.

Restart the terminal after granting permissions.

---

## Optional: GUI helper (PyObjC)

Scripts using the `Gui` class on macOS use the Cocoa helper
(`crates/ahk-box/helper/ahk-gui-mac.py`) powered by Python 3 and
`pyobjc-framework-Cocoa`. If you build from source or keep the helper beside
the binary, install PyObjC in a virtual environment:

```sh
python3 -m venv ~/.local/opt/ahk/venv
~/.local/opt/ahk/venv/bin/pip install pyobjc-framework-Cocoa
```

---

## Check that it works

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

The first line prints the surface summary count; the second executes a
one-line v2 script and prints the JSON report containing `"output":["hello"]`.

---

## Update and remove

- **Homebrew:** `brew upgrade ahk` / `brew uninstall ahk`
- **Release archive:** download and unpack the newer archive into
  `~/.local/opt/ahk`, then re-run `xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk`.
  To remove: `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`.

---

## When something goes wrong

- **"ahk" cannot be opened because the developer cannot be verified.** Run
  `xattr -dr com.apple.quarantine "$(readlink -f "$(command -v ahk)")"`.
- **Hotkeys, hotstrings, `Send`, or `WinList` fail or see no windows.** Grant
  **Accessibility** and **Input Monitoring** to your terminal in System
  Settings, then restart the terminal.
- **Window always-on-top, transparency (`WinSetTransparent`), or window region
  (`WinSetRegion`) are refused.** macOS Accessibility (`AXUIElement`) does not
  expose those attributes for windows of other applications; see
  [platforms.md](../platforms.md) and [freebsd-macos-audit.md](../freebsd-macos-audit.md).
