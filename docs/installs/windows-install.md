# Installing ahk on Windows

| [English](windows-install.md) | [Español](es/windows-install.md) | [Português (Brasil)](pt-BR/windows-install.md) | [Français](fr/windows-install.md) | [Italiano](it/windows-install.md) | [Polski](pl/windows-install.md) | [Türkçe](tr/windows-install.md) | [Deutsch](de/windows-install.md) | [Русский](ru/windows-install.md) | [日本語](ja/windows-install.md) | [中文（简体）](zh/windows-install.md) | [繁體中文](zh-Hant/windows-install.md) | [한국어](ko/windows-install.md) |

Language: English


> **Related pages:** [Windows platform guide](../platforms/windows.md) · [Platforms portal](../platforms.md) · [Windows legacy (XP/7)](../windows-legacy.md) · Other OSes: [Linux](linux-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Welcome! Getting `ahk` running on Windows takes less than a minute — whether you are on Windows 10/11 (x64 or ARM64), 32-bit Windows, or legacy Windows XP.

> **Fastest way to install:** Copy one of these into PowerShell or Windows Terminal:
>
> ```powershell
> winget install danalec.ahk
> ```
>
> Or with [Scoop](https://scoop.sh):
>
> ```powershell
> scoop bucket add alts https://github.com/danalec/scoop-alts
> scoop install alts/ahk
> ```
>
> Setting up an AI coding assistant? Run `ahk --mcp-config all` right after installing to configure Claude, Cursor, Antigravity, VS Code, or Codex in one step.

If you prefer a portable ZIP with no package manager, jump to [Option 3: Portable ZIP archive](#option-3-portable-zip-archive) below.

- [Which release file to choose](#which-release-file-to-choose)
- [Option 1: Winget](#option-1-winget)
- [Option 2: Scoop](#option-2-scoop)
- [Option 3: Portable ZIP archive](#option-3-portable-zip-archive)
- [Check that it works](#check-that-it-works)
- [Update and remove](#update-and-remove)
- [When something goes wrong](#when-something-goes-wrong)

---

## Which release file to choose

Check your architecture in PowerShell:

```powershell
$env:PROCESSOR_ARCHITECTURE
```

Download the matching ZIP (and its `.sha256` checksum) from the
[latest release](https://github.com/danalec/ahk/releases/latest):

| Your Windows | Release archive | Notes |
|---|---|---|
| Windows 10 / 11 (64-bit x86_64) | `ahk-v0.9.12-x86_64-windows.zip` | Statically links the C runtime; runs on a clean Windows 10/11 without VC++ Redistributable |
| Windows 11 on ARM (Snapdragon / ARM64) | `ahk-v0.9.12-aarch64-windows.zip` | Native ARM64 binary with static CRT; `DllCall` is refused until an ARM64 trampoline is added |
| 32-bit Windows (XP SP3 through Windows 10 32-bit) | `ahk-v0.9.12-i686-windows-xp.zip` | Built for the XP SP3 import floor; runs on any 32-bit or 64-bit Windows |
| Windows XP x64 SP2 | `ahk-v0.9.12-x86_64-windows-xp.zip` | Built for the XP x64 SP2 import floor (see [windows-legacy.md](../windows-legacy.md)) |

`0.9.12` is the version of the release this page was written against; replace
it with the newer version number on later releases.

---

## Option 1: Winget

Open PowerShell or Windows Terminal and run:

```powershell
winget install danalec.ahk
```

To upgrade later: `winget upgrade danalec.ahk`.
To uninstall: `winget uninstall danalec.ahk`.

---

## Option 2: Scoop

If you use [Scoop](https://scoop.sh):

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

To upgrade later: `scoop update ahk`.
To uninstall: `scoop uninstall ahk`.

---

## Option 3: Portable ZIP archive

1. **Download the ZIP and its `.sha256` file** from the
   [latest release](https://github.com/danalec/ahk/releases/latest), or via
   PowerShell (example for x64):

   ```powershell
   $ver = "0.9.12"
   $file = "ahk-v$ver-x86_64-windows.zip"
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file" -OutFile $file
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file.sha256" -OutFile "$file.sha256"
   ```

2. **Verify the SHA-256 checksum**:

   ```powershell
   $expected = (Get-Content "$file.sha256").Split()[0].ToLower()
   $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
   if ($actual -eq $expected) { "OK" } else { throw "Checksum mismatch!" }
   ```

3. **Extract to a permanent folder** (for example `%LOCALAPPDATA%\Programs\ahk`):

   ```powershell
   $dest = "$env:LOCALAPPDATA\Programs\ahk"
   Expand-Archive -Path $file -DestinationPath $dest -Force
   ```

   The executable is inside the extracted subfolder (for example
   `%LOCALAPPDATA%\Programs\ahk\ahk-v0.9.12-x86_64-windows\ahk.exe`). You can
   move `ahk.exe`, `README.md`, and `LICENSE` directly into `$dest`.

4. **Add `$dest` to your user `PATH`** (open a new terminal afterwards):

   ```powershell
   $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($userPath -notlike "*$dest*") {
       [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
   }
   ```

---

## Check that it works

In a new PowerShell or Command Prompt window:

```powershell
ahk --surface | Select-Object -Last 1
'MsgBox "hello"' | ahk
```

The first command prints the surface summary count. The second executes a
one-line v2 script and prints the JSON report containing `"output":["hello"]`.

To run a `.ahk` file:

```powershell
ahk path\to\script.ahk
ahk --dialect=v1 path\to\legacy.ahk
```

---

## Update and remove

- **Winget:** `winget upgrade danalec.ahk` / `winget uninstall danalec.ahk`
- **Scoop:** `scoop update ahk` / `scoop uninstall ahk`
- **Portable ZIP:** replace `ahk.exe` with the newer release archive, or
  delete `%LOCALAPPDATA%\Programs\ahk` to remove it.

---

## When something goes wrong

- **Windows SmartScreen prompts "Windows protected your PC".** The release
  binary is not Authenticode-signed. Verify the `.sha256` checksum first, then
  click **More info → Run anyway** (or run `Unblock-File .\ahk.exe` in
  PowerShell).
- **`ahk` is not recognized as an internal or external command.** Close and
  reopen your terminal so the updated user `PATH` takes effect, or confirm
  that `ahk.exe` sits directly inside the folder added to `PATH`.
- **`DllCall` fails on Windows 11 ARM64.** Native ARM64 `DllCall` trampolines
  are not implemented yet; all other Windows capabilities (GUI, windows,
  input, hotkeys, COM, registry, files) run natively. If you need `DllCall` on
  ARM64 today, use the `x86_64-windows` archive under Windows 11's built-in
  x64 emulation.
- **Running on Windows XP or Windows 7.** See [windows-legacy.md](../windows-legacy.md)
  for the measured import floor and target details.
