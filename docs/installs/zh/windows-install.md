# 在 Windows 上安装 ahk

| [English](../windows-install.md) | [Español](../es/windows-install.md) | [Português (Brasil)](../pt-BR/windows-install.md) | [Français](../fr/windows-install.md) | [Italiano](../it/windows-install.md) | [Polski](../pl/windows-install.md) | [Türkçe](../tr/windows-install.md) | [Deutsch](../de/windows-install.md) | [Русский](../ru/windows-install.md) | [日本語](../ja/windows-install.md) | [中文（简体）](windows-install.md) | [繁體中文](../zh-Hant/windows-install.md) | [한국어](../ko/windows-install.md) |

Language: 中文（简体）


> **相关页面：** [Windows 平台指南](../../platforms/windows.md) · [平台门户](../../platforms.md) · [旧版 Windows（XP/7）](../../windows-legacy.md) · 其他操作系统：[Linux](linux-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Windows 的分步安装指南（Windows 10/11 x64、Windows 11 ARM64、32 位
Windows，以及旧版 Windows XP）。

- [如何选择发布文件](#如何选择发布文件)
- [选项 1：Winget](#选项-1winget)
- [选项 2：Scoop](#选项-2scoop)
- [选项 3：便携 ZIP 压缩包](#选项-3便携-zip-压缩包)
- [检查是否可用](#检查是否可用)
- [更新与卸载](#更新与卸载)
- [出问题时怎么办](#出问题时怎么办)

---

## 如何选择发布文件

在 PowerShell 中查看你的架构：

```powershell
$env:PROCESSOR_ARCHITECTURE
```

从[最新发布](https://github.com/danalec/ahk/releases/latest)下载对应的
ZIP（及其 `.sha256` 校验文件）：

| 你的 Windows | 发布压缩包 | 说明 |
|---|---|---|
| Windows 10 / 11（64 位 x86_64） | `ahk-v0.9.10-x86_64-windows.zip` | 静态链接 C 运行库；在没有 VC++ Redistributable 的干净 Windows 10/11 上也能运行 |
| ARM 上的 Windows 11（Snapdragon / ARM64） | `ahk-v0.9.10-aarch64-windows.zip` | 静态 CRT 的原生 ARM64 二进制；在加入 ARM64 trampoline 之前，`DllCall` 会被拒绝 |
| 32 位 Windows（XP SP3 到 Windows 10 32 位） | `ahk-v0.9.10-i686-windows-xp.zip` | 按 XP SP3 的导入下限构建；可在任何 32 位或 64 位 Windows 上运行 |
| Windows XP x64 SP2 | `ahk-v0.9.10-x86_64-windows-xp.zip` | 按 XP x64 SP2 的导入下限构建（见 [windows-legacy.md](../../windows-legacy.md)） |

`0.9.10` 是本页撰写时所依据的发布版本；在更新的版本上，请把它换成新的
版本号。

---

## 选项 1：Winget

打开 PowerShell 或 Windows Terminal，然后运行：

```powershell
winget install danalec.ahk
```

以后升级：`winget upgrade danalec.ahk`。
卸载：`winget uninstall danalec.ahk`。

---

## 选项 2：Scoop

如果你使用 [Scoop](https://scoop.sh)：

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

以后升级：`scoop update ahk`。
卸载：`scoop uninstall ahk`。

---

## 选项 3：便携 ZIP 压缩包

1. **下载 ZIP 及其 `.sha256` 文件**，可来自
   [最新发布](https://github.com/danalec/ahk/releases/latest)，或通过
   PowerShell（以 x64 为例）：

   ```powershell
   $ver = "0.9.10"
   $file = "ahk-v$ver-x86_64-windows.zip"
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file" -OutFile $file
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file.sha256" -OutFile "$file.sha256"
   ```

2. **校验 SHA-256 校验和**：

   ```powershell
   $expected = (Get-Content "$file.sha256").Split()[0].ToLower()
   $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
   if ($actual -eq $expected) { "OK" } else { throw "Checksum mismatch!" }
   ```

3. **解压到一个固定文件夹**（例如 `%LOCALAPPDATA%\Programs\ahk`）：

   ```powershell
   $dest = "$env:LOCALAPPDATA\Programs\ahk"
   Expand-Archive -Path $file -DestinationPath $dest -Force
   ```

   可执行文件位于解压出的子文件夹内（例如
   `%LOCALAPPDATA%\Programs\ahk\ahk-v0.9.10-x86_64-windows\ahk.exe`）。你可以
   把 `ahk.exe`、`README.md` 与 `LICENSE` 直接移到 `$dest` 中。

4. **把 `$dest` 加入用户 `PATH`**（之后请重新打开终端）：

   ```powershell
   $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($userPath -notlike "*$dest*") {
       [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
   }
   ```

---

## 检查是否可用

在新的 PowerShell 或命令提示符窗口中：

```powershell
ahk --surface | Select-Object -Last 1
'MsgBox "hello"' | ahk
```

第一条命令打印表面（surface）的条目数汇总。第二条执行一段单行的 v2
脚本，并打印包含 `"output":["hello"]` 的 JSON 报告。

运行 `.ahk` 文件：

```powershell
ahk path\to\script.ahk
ahk --dialect=v1 path\to\legacy.ahk
```

---

## 更新与卸载

- **Winget：**`winget upgrade danalec.ahk` / `winget uninstall danalec.ahk`
- **Scoop：**`scoop update ahk` / `scoop uninstall ahk`
- **便携 ZIP：**用较新版本的发布压缩包替换 `ahk.exe`，或删除
  `%LOCALAPPDATA%\Programs\ahk` 来卸载。

---

## 出问题时怎么办

- **Windows SmartScreen 提示“Windows 已保护你的电脑”。**发布二进制没有
  Authenticode 签名。请先校验 `.sha256` 校验和，再点击 **更多信息 → 仍要运行**
  （或在 PowerShell 中运行 `Unblock-File .\ahk.exe`）。
- **`ahk` 不是内部或外部命令。**关闭并重新打开终端，让更新后的用户 `PATH`
  生效，或确认 `ahk.exe` 直接位于加入 `PATH` 的那个文件夹中。
- **在 Windows 11 ARM64 上 `DllCall` 失败。**原生 ARM64 的 `DllCall`
  trampoline 尚未实现；Windows 的其他能力（GUI、窗口、输入、热键、COM、
  注册表、文件）都以原生方式运行。如果现在就需要在 ARM64 上使用 `DllCall`，
  请在 Windows 11 内置的 x64 模拟下使用 `x86_64-windows` 压缩包。
- **在 Windows XP 或 Windows 7 上运行。**实测的导入下限与目标平台的细节见
  [windows-legacy.md](../../windows-legacy.md)。
