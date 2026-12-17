# 在 macOS 上安装 ahk

| [English](../macos-install.md) | [Español](../es/macos-install.md) | [Português (Brasil)](../pt-BR/macos-install.md) | [Français](../fr/macos-install.md) | [Italiano](../it/macos-install.md) | [Polski](../pl/macos-install.md) | [Türkçe](../tr/macos-install.md) | [Deutsch](../de/macos-install.md) | [Русский](../ru/macos-install.md) | [日本語](../ja/macos-install.md) | [中文（简体）](macos-install.md) | [繁體中文](../zh-Hant/macos-install.md) | [한국어](../ko/macos-install.md) |

Language: 中文（简体）


> **相关页面：** [macOS 平台指南](../../platforms/macos.md) · [平台门户](../../platforms.md) · [macOS 与 FreeBSD 审计](../../freebsd-macos-audit.md) · 其他操作系统：[Windows](windows-install.md) · [Linux](linux-install.md) · [FreeBSD](freebsd-install.md)

macOS 的分步安装指南（Apple Silicon `aarch64`、Intel `x86_64` 与
universal2 二进制）。

- [如何选择发布文件](#如何选择发布文件)
- [选项 1：Homebrew](#选项-1homebrew)
- [选项 2：发布压缩包](#选项-2发布压缩包)
- [桌面自动化的权限](#桌面自动化的权限)
- [可选：GUI 辅助程序（PyObjC）](#可选gui-辅助程序pyobjc)
- [检查是否可用](#检查是否可用)
- [更新与卸载](#更新与卸载)
- [出问题时怎么办](#出问题时怎么办)

---

## 如何选择发布文件

在终端中查看你的架构：

```sh
uname -m    # arm64 (Apple Silicon) or x86_64 (Intel)
```

从[最新发布](https://github.com/danalec/ahk/releases/latest)下载对应的
压缩包（及其 `.sha256` 校验文件）：

| 你的 Mac | 发布压缩包 | 最低 macOS |
|---|---|---|
| 任何 Mac（Apple Silicon 或 Intel） | `ahk-v0.9.11-universal2-macos.tar.gz` | 11.0（Apple Silicon）/ 10.13（Intel） |
| Apple Silicon（`arm64`：M1/M2/M3/M4） | `ahk-v0.9.11-aarch64-macos.tar.gz` | macOS 11.0（Big Sur） |
| Intel（`x86_64`） | `ahk-v0.9.11-x86_64-macos.tar.gz` | macOS 10.13（High Sierra） |

`0.9.11` 是本页撰写时所依据的发布版本；在更新的版本上，请把它换成新的
版本号。

---

## 选项 1：Homebrew

```sh
brew install danalec/ahk/ahk
```

以后升级：`brew upgrade ahk`。
卸载：`brew uninstall ahk`。

---

## 选项 2：发布压缩包

1. **下载压缩包与校验文件**（示例使用 `universal2`，它在 Apple Silicon
   与 Intel Mac 上都原生运行）：

   ```sh
   VER=0.9.11
   FILE="ahk-v${VER}-universal2-macos.tar.gz"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}"
   curl -LO "https://github.com/danalec/ahk/releases/download/v${VER}/${FILE}.sha256"
   ```

2. **校验校验和**：

   ```sh
   shasum -a 256 -c "${FILE}.sha256"
   ```

   输出必须以 `: OK` 结尾。

3. **解压并安装到你的 `PATH` 中**：

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf "${FILE}" -C ~/.local/opt/ahk --strip-components=1
   ln -sf ../opt/ahk/ahk ~/.local/bin/ahk
   ```

4. **清除 Gatekeeper 的隔离标记。**发布二进制没有用 Apple Developer ID
   签名，因此在清除扩展属性之前，macOS 会隔离下载来的文件：

   ```sh
   xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk
   ```

5. **确保 `~/.local/bin` 在你的 `PATH` 中**（对于 `zsh`，macOS 的默认
   shell）：

   ```sh
   echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
   source ~/.zshrc
   ```

---

## 桌面自动化的权限

运行纯脚本（文件、数学、文本、JSON、正则）不需要额外权限。发送按键/点击、
注册全局热键或热字串、运行 `InputHook`，或检查/移动其他应用窗口的脚本，
需要为运行 `ahk` 的终端应用（Terminal、iTerm2、WezTerm 等）授予 macOS
隐私权限：

1. **系统设置 → 隐私与安全性 → 辅助功能**：启用你的终端应用（`Send`、
   `Click`、`WinMove`、`WinActivate`、`ControlGet*` 与 `AXUIElement` 窗口
   检查都需要它）。
2. **系统设置 → 隐私与安全性 → 输入监视**：启用你的终端应用（`CGEventTap`
   热字串与实时 `InputHook` 都需要它）。
3. **系统设置 → 隐私与安全性 → 屏幕与系统音频录制**：如果你的脚本使用
   `PixelGetColor`、`PixelSearch` 或 `ImageSearch`，请启用你的终端应用。

授予权限后请重启终端。

---

## 可选：GUI 辅助程序（PyObjC）

在 macOS 上使用 `Gui` 类的脚本，依赖由 Python 3 与
`pyobjc-framework-Cocoa` 驱动的 Cocoa 辅助程序
（`crates/ahk-box/helper/ahk-gui-mac.py`）。如果你从源码构建，或把辅助
程序放在二进制旁边，请在虚拟环境中安装 PyObjC：

```sh
python3 -m venv ~/.local/opt/ahk/venv
~/.local/opt/ahk/venv/bin/pip install pyobjc-framework-Cocoa
```

---

## 检查是否可用

```sh
ahk --surface | tail -n 1
echo 'MsgBox "hello"' | ahk
```

第一条命令打印表面（surface）的条目数汇总；第二条执行一段单行的 v2
脚本，并打印包含 `"output":["hello"]` 的 JSON 报告。

---

## 更新与卸载

- **Homebrew：**`brew upgrade ahk` / `brew uninstall ahk`
- **发布压缩包：**下载较新的压缩包并解压到 `~/.local/opt/ahk`，然后重新运行
  `xattr -dr com.apple.quarantine ~/.local/opt/ahk/ahk`。
  卸载：`rm -rf ~/.local/opt/ahk ~/.local/bin/ahk`。

---

## 出问题时怎么办

- **“ahk”无法打开，因为无法验证开发者。**请运行
  `xattr -dr com.apple.quarantine "$(readlink -f "$(command -v ahk)")"`。
- **热键、热字串、`Send` 或 `WinList` 失败，或看不到任何窗口。**请在系统
  设置中为终端授予**辅助功能**与**输入监视**权限，然后重启终端。
- **窗口置顶、透明度（`WinSetTransparent`）或窗口区域（`WinSetRegion`）
  被拒绝。**macOS 的辅助功能（`AXUIElement`）不会为他应用窗口暴露这些
  属性；见 [platforms.md](../../platforms.md) 与
  [freebsd-macos-audit.md](../../freebsd-macos-audit.md)。
