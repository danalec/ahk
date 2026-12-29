# 在 FreeBSD 上安装 ahk

| [English](../freebsd-install.md) | [Español](../es/freebsd-install.md) | [Português (Brasil)](../pt-BR/freebsd-install.md) | [Français](../fr/freebsd-install.md) | [Italiano](../it/freebsd-install.md) | [Polski](../pl/freebsd-install.md) | [Türkçe](../tr/freebsd-install.md) | [Deutsch](../de/freebsd-install.md) | [Русский](../ru/freebsd-install.md) | [日本語](../ja/freebsd-install.md) | [中文（简体）](freebsd-install.md) | [繁體中文](../zh-Hant/freebsd-install.md) | [한국어](../ko/freebsd-install.md) |

Language: 中文（简体）


> **相关页面：** [FreeBSD 平台指南](../../platforms/freebsd.md) · [平台门户](../../platforms.md) · [macOS 与 FreeBSD 审计](../../freebsd-macos-audit.md) · 其他操作系统：[Windows](windows-install.md) · [macOS](macos-install.md) · [Linux](linux-install.md)

本页是 FreeBSD（原生 X11 后端）的安装指南。FreeBSD 目前通过 Cargo
从源码安装；尚未为 FreeBSD 发布预编译的发布压缩包。

- [1 安装依赖](#1-安装依赖)
- [2 安装 ahk](#2-安装-ahk)
- [3 可选：为进程内存挂载 procfs](#3-可选为进程内存挂载-procfs)
- [4 检查是否可用](#4-检查是否可用)
- [更新与卸载](#更新与卸载)
- [FreeBSD 上可用的功能](#freebsd-上可用的功能)

---

## 1 安装依赖

安装 Rust 工具链，以及桌面后端在运行期动态加载的 X11 运行库：

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
```

如果你的脚本通过 GTK 辅助程序打开 `Gui` 窗口或托盘图标，还要安装
Python 与 GTK 3 绑定：

```sh
sudo pkg install python3 py311-gobject3 gtk3
```

（如果你的 FreeBSD 软件包分支使用更新的默认 Python 版本，请调整
`py311-` 前缀。）

---

## 2 安装 ahk

### 从 crates.io 安装

```sh
cargo install ahk-cli
```

确保 `~/.cargo/bin` 在你的 `PATH` 中。

### 从 git 检出安装

```sh
git clone https://github.com/danalec/ahk.git
cd ahk
cargo build --release --locked -p ahk-cli
```

生成的二进制在 `target/release/ahk`。如果打算使用 GTK 的 GUI/托盘
辅助程序，请把它与 `helper/` 目录（`crates/ahk-box/helper/`）放在一起：

```sh
mkdir -p ~/.local/opt/ahk/helper ~/.local/bin
cp target/release/ahk ~/.local/opt/ahk/ahk
cp crates/ahk-box/helper/ahk-gui.py crates/ahk-box/helper/ahk-tray.py ~/.local/opt/ahk/helper/
ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
```

---

## 3 可选：为进程内存挂载 procfs

通过 `/proc/self/mem` 读取进程内存的脚本需要挂载 `procfs`：

```sh
sudo mount -t procfs proc /proc
```

要在重启后保持挂载，请把下面一行加入 `/etc/fstab`：

```text
proc /proc procfs rw 0 0
```

---

## 4 检查是否可用

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

第一条命令打印表面（surface）的条目数汇总；第二条执行一段单行的
v2 脚本，并打印包含 `"output":["hello"]` 的 JSON 报告。

---

## 更新与卸载

- **Cargo：**`cargo install ahk-cli --force` / `cargo uninstall ahk-cli`
- **手动安装：**重新构建并替换 `~/.local/opt/ahk/ahk`，或运行
  `rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`。

---

## FreeBSD 上可用的功能

FreeBSD 使用原生 X11 后端：

- XTEST 键盘与指针输入
- `XGrabKey` 根窗口热键
- Xlib 窗口列举、激活、几何、样式与消息
- RandR 1.4/1.5 显示器枚举，以及 `XGetImage` 屏幕捕获
- 原生 `dlopen`/`dlsym`（`DllCall`）
- 挂载 `procfs` 之后的 `/proc/self/mem`

逐台主机的完整对照见 [platforms.md](../../platforms.md)、
[freebsd-macos-audit.md](../../freebsd-macos-audit.md) 与
[capabilities.md](../../capabilities.md)。
