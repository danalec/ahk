# 在 FreeBSD 上安裝 ahk

| [English](../freebsd-install.md) | [Español](../es/freebsd-install.md) | [Português (Brasil)](../pt-BR/freebsd-install.md) | [Français](../fr/freebsd-install.md) | [Italiano](../it/freebsd-install.md) | [Polski](../pl/freebsd-install.md) | [Türkçe](../tr/freebsd-install.md) | [Deutsch](../de/freebsd-install.md) | [Русский](../ru/freebsd-install.md) | [日本語](../ja/freebsd-install.md) | [中文（简体）](../zh/freebsd-install.md) | [繁體中文](freebsd-install.md) | [한국어](../ko/freebsd-install.md) |

Language: 繁體中文


> **相關頁面：** [FreeBSD 平台指南](../../platforms/freebsd.md) · [平台總覽](../../platforms.md) · [macOS 與 FreeBSD 稽核](../../freebsd-macos-audit.md) · 其他作業系統：[Windows](windows-install.md) · [macOS](macos-install.md) · [Linux](linux-install.md)

FreeBSD（原生 X11 後端）的安裝指南。FreeBSD 目前透過 Cargo 從原始碼安裝；
尚未為 FreeBSD 發佈預先建置的發行封存檔。

- [1 安裝相依套件](#1-安裝相依套件)
- [2 安裝 ahk](#2-安裝-ahk)
- [3 選用：為行程記憶體掛載 procfs](#3-選用為行程記憶體掛載-procfs)
- [4 檢查是否可用](#4-檢查是否可用)
- [更新與移除](#更新與移除)
- [在 FreeBSD 上可用的功能](#在-freebsd-上可用的功能)

---

## 1 安裝相依套件

安裝 Rust 工具鏈，以及桌面後端在執行期動態載入的 X11 執行期程式庫：

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
```

如果你的腳本會透過 GTK 輔助程式開啟 `Gui` 視窗或托盤圖示，也請安裝
Python 與 GTK 3 繫結：

```sh
sudo pkg install python3 py311-gobject3 gtk3
```

（如果你的 FreeBSD 套件分支使用較新的預設 Python 版本，請調整 `py311-` 前綴。）

---

## 2 安裝 ahk

### 從 crates.io 安裝

```sh
cargo install ahk-cli
```

確保 `~/.cargo/bin` 在你的 `PATH` 中。

### 從 git 檢出安裝

```sh
git clone https://github.com/danalec/ahk.git
cd ahk
cargo build --release --locked -p ahk-cli
```

建置出來的執行檔位於 `target/release/ahk`。如果你打算使用 GTK GUI/托盤
輔助程式，請將它連同 `helper/` 目錄（`crates/ahk-box/helper/`）一起複製：

```sh
mkdir -p ~/.local/opt/ahk/helper ~/.local/bin
cp target/release/ahk ~/.local/opt/ahk/ahk
cp crates/ahk-box/helper/ahk-gui.py crates/ahk-box/helper/ahk-tray.py ~/.local/opt/ahk/helper/
ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
```

---

## 3 選用：為行程記憶體掛載 procfs

透過 `/proc/self/mem` 讀取行程記憶體的腳本需要掛載 `procfs`：

```sh
sudo mount -t procfs proc /proc
```

若要在重新開機後仍然有效，請加入 `/etc/fstab`：

```text
proc /proc procfs rw 0 0
```

---

## 4 檢查是否可用

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

第一行會印出介面摘要的數量；第二行會執行一行 v2 腳本，並印出包含
`"output":["hello"]` 的 JSON 報告。

---

## 更新與移除

- **Cargo：** `cargo install ahk-cli --force` / `cargo uninstall ahk-cli`
- **手動安裝：** 重新建置並取代 `~/.local/opt/ahk/ahk`，或執行
  `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`。

---

## 在 FreeBSD 上可用的功能

FreeBSD 使用原生 X11 後端：

- XTEST 鍵盤與指標輸入
- `XGrabKey` 根視窗熱鍵
- Xlib 視窗列舉、啟用、幾何、樣式與訊息傳遞
- RandR 1.4/1.5 螢幕列舉與 `XGetImage` 螢幕擷取
- 原生 `dlopen`/`dlsym`（`DllCall`）
- 掛載 `procfs` 時的 `/proc/self/mem`

完整的主機逐項對照請見 [platforms.md](../../platforms.md)、
[freebsd-macos-audit.md](../../freebsd-macos-audit.md) 與
[capabilities.md](../../capabilities.md)。
