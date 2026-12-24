# 在 macOS 上安裝 ahk

| [English](../macos-install.md) | [Español](../es/macos-install.md) | [Português (Brasil)](../pt-BR/macos-install.md) | [Français](../fr/macos-install.md) | [Italiano](../it/macos-install.md) | [Polski](../pl/macos-install.md) | [Türkçe](../tr/macos-install.md) | [Deutsch](../de/macos-install.md) | [Русский](../ru/macos-install.md) | [日本語](../ja/macos-install.md) | [中文（简体）](../zh/macos-install.md) | [繁體中文](macos-install.md) | [한국어](../ko/macos-install.md) |

Language: 繁體中文


> **相關頁面：** [macOS 平台指南](../../platforms/macos.md) · [平台總覽](../../platforms.md) · [macOS 與 FreeBSD 稽核](../../freebsd-macos-audit.md) · 其他作業系統：[Windows](windows-install.md) · [Linux](linux-install.md) · [FreeBSD](freebsd-install.md)

macOS 的逐步安裝指南（Apple Silicon `aarch64`、Intel `x86_64` 與 universal2
二進位檔）。

- [要選擇哪個發行檔案](#要選擇哪個發行檔案)
- [選項 1：Homebrew](#選項-1homebrew)
- [選項 2：發行封存檔](#選項-2發行封存檔)
- [桌面自動化的權限](#桌面自動化的權限)
- [選用：GUI 輔助程式（PyObjC）](#選用gui-輔助程式pyobjc)
- [檢查是否可用](#檢查是否可用)
- [更新與移除](#更新與移除)
- [發生問題時](#發生問題時)

---

## 要選擇哪個發行檔案

在終端機中檢查你的架構：

```sh
uname -m    # arm64 (Apple Silicon) or x86_64 (Intel)
```

從[最新發行](https://github.com/danalec/ahk/releases/latest)下載對應的封存檔
（以及它的 `.sha256` 校驗和）：

| 你的 Mac | 發行封存檔 | 最低 macOS |
|---|---|---|
| 任何 Mac（Apple Silicon 或 Intel） | `ahk-v0.9.16-universal2-macos.tar.gz` | 11.0（Apple Silicon）/ 10.13（Intel） |
| Apple Silicon（`arm64`：M1/M2/M3/M4） | `ahk-v0.9.16-aarch64-macos.tar.gz` | macOS 11.0（Big Sur） |
| Intel（`x86_64`） | `ahk-v0.9.16-x86_64-macos.tar.gz` | macOS 10.13（High Sierra） |

`0.9.16` 是撰寫本頁時所依據的發行版本；日後的發行請改用較新的版本號。

---

## 選項 1：Homebrew

```sh
brew install danalec/ahk/ahk
```

日後升級：`brew upgrade ahk`。
解除安裝：`brew uninstall ahk`。

---

## 選項 2：發行封存檔

1. **下載封存檔與校驗和**（以下以 `universal2` 為例，它能在 Apple Silicon
   與 Intel Mac 上原生執行）：

   ```sh
   VER=0.9.16
   FILE="ahk-v${VER}-universal2-macos.tar.gz"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}.sha256"
   ```

2. **驗證校驗和**：

   ```sh
   shasum -a 256 -c "${FILE}.sha256"
   ```

   輸出必須以 `: OK` 結尾。

3. **解開封存檔並安裝到你的 `PATH`**：

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf "${FILE}" -C ~/.local/opt/ahk --strip-components=1
   ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
   ```

4. **移除 Gatekeeper 隔離標記。** 發行的二進位檔並未以 Apple Developer ID
   簽署，因此 macOS 會隔離下載的檔案，直到你清除該擴充屬性：

   ```sh
   xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk
   ```

5. **確保 `~/.local/bin` 在你的 `PATH` 中**（`zsh` 是 macOS 的預設
   shell）：

   ```sh
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   source ~/.zshrc
   ```

---

## 桌面自動化的權限

執行純腳本（檔案、數學、文字、JSON、正規表達式）不需要額外權限。會送出
按鍵/點擊、註冊全域熱鍵或熱字串、執行 `InputHook`，或檢視/移動其他應用程式
視窗的腳本，則需要為執行 `ahk` 的終端機應用程式（Terminal、iTerm2、
WezTerm 等）取得 macOS 隱私授權：

1. **系統設定 → 隱私權與安全性 → 輔助使用**：啟用你的終端機應用程式
   （`Send`、`Click`、`WinMove`、`WinActivate`、`ControlGet*` 與
   `AXUIElement` 視窗檢視皆需要）。
2. **系統設定 → 隱私權與安全性 → 輸入監控**：啟用你的終端機應用程式
   （`CGEventTap` 熱字串與即時 `InputHook` 需要）。
3. **系統設定 → 隱私權與安全性 → 螢幕與系統音訊錄製**：若你的腳本使用
   `PixelGetColor`、`PixelSearch` 或 `ImageSearch`，請啟用你的終端機
   應用程式。

授予權限後請重新啟動終端機。

---

## 選用：GUI 輔助程式（PyObjC）

在 macOS 上使用 `Gui` 類別的腳本會使用 Cocoa 輔助程式
（`crates/ahk-box/helper/ahk-gui-mac.py`），它由 Python 3 與
`pyobjc-framework-Cocoa` 驅動。如果你是從原始碼建置，或把輔助程式放在
執行檔旁邊，請在虛擬環境中安裝 PyObjC：

```sh
python3 -m venv ~/.local/opt/ahk/venv
~/.local/opt/ahk/venv/bin/pip install pyobjc-framework-Cocoa
```

---

## 檢查是否可用

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

第一行會印出介面摘要的數量；第二行會執行一行 v2 腳本，並印出包含
`"output":["hello"]` 的 JSON 報告。

---

## 更新與移除

- **Homebrew：** `brew upgrade ahk` / `brew uninstall ahk`
- **發行封存檔：** 下載較新的封存檔並解開到 `~/.local/opt/ahk`，然後
  重新執行 `xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk`。
  移除：`rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`。

---

## 發生問題時

- **無法打開「ahk」，因為無法驗證開發者。** 請執行
  `xattr -dr com.apple.quarantine "$(readlink -f "$(command -v ahk)")"`。
- **熱鍵、熱字串、`Send` 或 `WinList` 失敗，或看不到任何視窗。** 請在系統
  設定中為你的終端機授予**輔助使用**與**輸入監控**，然後重新啟動終端機。
- **視窗置頂、透明度（`WinSetTransparent`）或視窗區域（`WinSetRegion`）
  遭到拒絕。** macOS 的輔助使用（`AXUIElement`）不會為其他應用程式的視窗
  暴露這些屬性；請見 [platforms.md](../../platforms.md) 與
  [freebsd-macos-audit.md](../../freebsd-macos-audit.md)。
