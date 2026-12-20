# 在 Windows 上安裝 ahk

| [English](../windows-install.md) | [Español](../es/windows-install.md) | [Português (Brasil)](../pt-BR/windows-install.md) | [Français](../fr/windows-install.md) | [Italiano](../it/windows-install.md) | [Polski](../pl/windows-install.md) | [Türkçe](../tr/windows-install.md) | [Deutsch](../de/windows-install.md) | [Русский](../ru/windows-install.md) | [日本語](../ja/windows-install.md) | [中文（简体）](../zh/windows-install.md) | [繁體中文](windows-install.md) | [한국어](../ko/windows-install.md) |

Language: 繁體中文


> **相關頁面：** [Windows 平台指南](../../platforms/windows.md) · [平台總覽](../../platforms.md) · [舊版 Windows（XP/7）](../../windows-legacy.md) · 其他作業系統：[Linux](linux-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

Windows 的逐步安裝指南（Windows 10/11 x64、Windows 11 ARM64、32 位元
Windows 與舊版 Windows XP）。

- [要選擇哪個發行檔案](#要選擇哪個發行檔案)
- [選項 1：Winget](#選項-1winget)
- [選項 2：Scoop](#選項-2scoop)
- [選項 3：可攜式 ZIP 封存檔](#選項-3可攜式-zip-封存檔)
- [檢查是否可用](#檢查是否可用)
- [更新與移除](#更新與移除)
- [發生問題時](#發生問題時)

---

## 要選擇哪個發行檔案

在 PowerShell 中檢查你的架構：

```powershell
$env:PROCESSOR_ARCHITECTURE
```

從[最新發行](https://github.com/danalec/ahk/releases/latest)下載對應的 ZIP
（以及它的 `.sha256` 校驗和）：

| 你的 Windows | 發行封存檔 | 備註 |
|---|---|---|
| Windows 10 / 11（64 位元 x86_64） | `ahk-v0.9.15-x86_64-windows.zip` | 靜態連結 C 執行期程式庫；可在沒有 VC++ 可轉散發套件的乾淨 Windows 10/11 上執行 |
| ARM 上的 Windows 11（Snapdragon / ARM64） | `ahk-v0.9.15-aarch64-windows.zip` | 原生 ARM64 二進位檔，靜態 CRT；在加入 ARM64 trampoline 之前，`DllCall` 會被拒絕 |
| 32 位元 Windows（XP SP3 到 Windows 10 32 位元） | `ahk-v0.9.15-i686-windows-xp.zip` | 為 XP SP3 的匯入下限而建置；可在任何 32 位元或 64 位元 Windows 上執行 |
| Windows XP x64 SP2 | `ahk-v0.9.15-x86_64-windows-xp.zip` | 為 XP x64 SP2 的匯入下限而建置（請見 [windows-legacy.md](../../windows-legacy.md)） |

`0.9.15` 是撰寫本頁時所依據的發行版本；日後的發行請改用較新的版本號。

---

## 選項 1：Winget

開啟 PowerShell 或 Windows Terminal 並執行：

```powershell
winget install danalec.ahk
```

日後升級：`winget upgrade danalec.ahk`。
解除安裝：`winget uninstall danalec.ahk`。

---

## 選項 2：Scoop

如果你使用 [Scoop](https://scoop.sh)：

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

日後升級：`scoop update ahk`。
解除安裝：`scoop uninstall ahk`。

---

## 選項 3：可攜式 ZIP 封存檔

1. **下載 ZIP 與它的 `.sha256` 檔**，可從[最新發行](https://github.com/danalec/ahk/releases/latest)，
   或透過 PowerShell（以 x64 為例）：

   ```powershell
   $ver = "0.9.15"
   $file = "ahk-v$ver-x86_64-windows.zip"
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file" -OutFile $file
   Invoke-WebRequest "https://github.com/danalec/ahk/releases/download/v$ver/$file.sha256" -OutFile "$file.sha256"
   ```

2. **驗證 SHA-256 校驗和**：

   ```powershell
   $expected = (Get-Content "$file.sha256").Split()[0].ToLower()
   $actual = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
   if ($actual -eq $expected) { "OK" } else { throw "Checksum mismatch!" }
   ```

3. **解壓縮到永久資料夾**（例如 `%LOCALAPPDATA%\Programs\ahk`）：

   ```powershell
   $dest = "$env:LOCALAPPDATA\Programs\ahk"
   Expand-Archive -Path $file -DestinationPath $dest -Force
   ```

   執行檔位於解壓縮後的子資料夾內（例如
   `%LOCALAPPDATA%\Programs\ahk\ahk-v0.9.15-x86_64-windows\ahk.exe`）。你可以
   把 `ahk.exe`、`README.md` 與 `LICENSE` 直接移到 `$dest`。

4. **將 `$dest` 加入你的使用者 `PATH`**（之後請開啟新的終端機）：

   ```powershell
   $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
   if ($userPath -notlike "*$dest*") {
       [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
   }
   ```

---

## 檢查是否可用

在新的 PowerShell 或命令提示字元視窗中：

```powershell
ahk --surface | Select-Object -Last 1
'MsgBox "hello"' | ahk
```

第一個命令會印出介面摘要的數量。第二個命令會執行一行 v2 腳本，並印出包含
`"output":["hello"]` 的 JSON 報告。

若要執行 `.ahk` 檔案：

```powershell
ahk path\to\script.ahk
ahk --dialect=v1 path\to\legacy.ahk
```

---

## 更新與移除

- **Winget：** `winget upgrade danalec.ahk` / `winget uninstall danalec.ahk`
- **Scoop：** `scoop update ahk` / `scoop uninstall ahk`
- **可攜式 ZIP：** 以較新的發行封存檔取代 `ahk.exe`，或刪除
  `%LOCALAPPDATA%\Programs\ahk` 來移除。

---

## 發生問題時

- **Windows SmartScreen 提示「Windows 已保護您的電腦」。** 發行的二進位檔
  並未以 Authenticode 簽署。請先驗證 `.sha256` 校驗和，然後點選
  **更多資訊 → 仍要執行**（或在 PowerShell 中執行 `Unblock-File .\ahk.exe`）。
- **`ahk` 不是內部或外部命令，也不是可執行的程式。** 請關閉並重新開啟
  終端機，讓更新後的使用者 `PATH` 生效，或確認 `ahk.exe` 直接位於加入
  `PATH` 的資料夾內。
- **`DllCall` 在 Windows 11 ARM64 上失敗。** 原生 ARM64 的 `DllCall`
  trampoline 尚未實作；其他所有 Windows 能力（GUI、視窗、輸入、熱鍵、COM、
  登錄檔、檔案）都以原生方式執行。如果你現在就需要在 ARM64 上使用
  `DllCall`，請在 Windows 11 內建的 x64 模擬下使用 `x86_64-windows`
  封存檔。
- **在 Windows XP 或 Windows 7 上執行。** 量測到的匯入下限與目標細節請見
  [windows-legacy.md](../../windows-legacy.md)。
