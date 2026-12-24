# 在 Linux 上安装 ahk

| [English](../linux-install.md) | [Español](../es/linux-install.md) | [Português (Brasil)](../pt-BR/linux-install.md) | [Français](../fr/linux-install.md) | [Italiano](../it/linux-install.md) | [Polski](../pl/linux-install.md) | [Türkçe](../tr/linux-install.md) | [Deutsch](../de/linux-install.md) | [Русский](../ru/linux-install.md) | [日本語](../ja/linux-install.md) | [中文（简体）](linux-install.md) | [繁體中文](../zh-Hant/linux-install.md) | [한국어](../ko/linux-install.md) |

Language: 中文（简体）


> **相关页面：** [Linux 平台指南](../../platforms/linux.md) · [平台门户](../../platforms.md) · [桌面后端](../../design/zh/desktop-backend.md) · 其他操作系统：[Windows](windows-install.md) · [macOS](macos-install.md) · [FreeBSD](freebsd-install.md)

`ahk` 命令的 Linux 分步安装指南，按发行版家族组织。这里的一切都只需要
一个终端。

本页的每条命令都在它所提到的每个发行版的干净系统上、针对 0.9.17 版本的
软件包运行过。清单在最后：[在哪里测量过](#在哪里测量过)。

- [你会得到什么](#你会得到什么)
- [步骤 0：查明你在运行什么](#步骤-0查明你在运行什么)
- [Debian 与 Ubuntu：.deb](#debian-与-ubuntudeb)
- [Linux Mint 分步操作：.deb](#linux-mint-分步操作deb)
- [Fedora、Red Hat、Rocky Linux、AlmaLinux、CentOS Stream：.rpm](#fedorared-hatrocky-linuxalmalinuxcentos-streamrpm)
- [openSUSE Leap 与 Tumbleweed：.rpm](#opensuse-leap-与-tumbleweedrpm)
- [Arch Linux、Manjaro 与 EndeavourOS：AUR](#arch-linuxmanjaro-与-endeavourosaur)
- [其他任何发行版：便携压缩包](#其他任何发行版便携压缩包)
- [检查是否可用](#检查是否可用)
- [更新与卸载](#更新与卸载)
- [出问题时怎么办](#出问题时怎么办)
- [在哪里测量过](#在哪里测量过)

---

## 你会得到什么

`ahk` 只是一条命令。它在 Linux 上运行 AutoHotkey 脚本——AutoHotkey 是
Windows 上那个同名程序的脚本语言：脚本可以打字、点击、读取屏幕、监听
键盘以等待热键，并打开自己的窗口。[language-guide.md](../../language-guide.md)
讲的是语言，[runner-and-report.md](../../runner-and-report.md) 讲的是这条
命令。

你的发行版的软件包会在磁盘上放四样东西：

| 内容 | 使用 .deb 时的位置 | 使用 .rpm 时的位置 |
|---|---|---|
| `ahk` 命令 | `/usr/bin/ahk`，指向二进制的链接 | 相同 |
| 二进制，以及为脚本绘制窗口与托盘的两个程序 | `/usr/lib/ahk/ahk` 与 `/usr/lib/ahk/helper/` | `/usr/libexec/ahk/ahk` 与 `/usr/libexec/ahk/helper/` |
| 应用菜单的条目，以及图标 | `/usr/share/applications/ahk.desktop` 与 `/usr/share/icons/hicolor/` | 相同 |
| README 与许可证 | `/usr/share/doc/ahk/` | `/usr/share/doc/ahk/` 与 `/usr/share/licenses/ahk/` |

软件包还会要求包管理器安装脚本接触桌面时所需的库——绘制窗口的 Python
与 GTK，以及用于键盘和指针的 X11 库——因此打开窗口的脚本在安装完成后
立刻就能工作。

## 步骤 0：查明你在运行什么

打开终端，输入这两行：

```sh
cat /etc/os-release      # the name of your distribution, and its version
uname -m                 # the kind of processor: x86_64, or aarch64
```

两个答案决定要下载哪个文件。第一个是发行版的名称（`PRETTY_NAME`，出现在
第一条命令的输出里）。第二个是处理器：回答 `x86_64` 的机器取文件名中带
`x86_64` 的文件，回答 `aarch64` 的机器——ARM 处理器，出现在小开发板上和
少数笔记本上——取带 `aarch64` 的文件。

然后打开发布页面：

https://github.com/danalec/ahk/releases/latest

展开 **Assets**。你的发行版需要的是这个文件：

| 你的发行版 | `x86_64` | `aarch64`（ARM64） |
|---|---|---|
| Debian、Ubuntu、Linux Mint | `ahk-v0.9.17-x86_64-linux-gnu.deb` | `ahk-v0.9.17-aarch64-linux-gnu.deb` |
| Fedora、Red Hat、Rocky Linux、AlmaLinux、CentOS Stream、openSUSE | `ahk-v0.9.17-x86_64-linux-gnu.rpm` | `ahk-v0.9.17-aarch64-linux-gnu.rpm` |
| Arch Linux、Manjaro、EndeavourOS | 没有：见 [Arch 一节](#arch-linuxmanjaro-与-endeavourosaur) | 没有：见 [Arch 一节](#arch-linuxmanjaro-与-endeavourosaur) |
| 任何其他发行版 | `ahk-v0.9.17-x86_64-linux-gnu.tar.gz` | `ahk-v0.9.17-aarch64-linux-gnu.tar.gz` |

每个文件旁边还有一个文件名以 `.sha256` 结尾的文件：它是前者的校验和，
用来检查下载是否完整。

`0.9.17` 是本页撰写时所依据的发布版本。在更新的版本上，文件名会带上新的
版本号，下面的命令照此替换即可。

## Debian 与 Ubuntu：.deb

这是所有仍受支持的 Debian 与 Ubuntu 的软件包。Linux Mint 在紧随其后的
一节里单独讲述。

1. **下载软件包及其校验和**，可从发布页面，也可在终端中下载：

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.17/ahk-v0.9.17-x86_64-linux-gnu.deb
   wget https://github.com/danalec/ahk/releases/download/v0.9.17/ahk-v0.9.17-x86_64-linux-gnu.deb.sha256
   ```

   `wget: command not found` 表示机器上没有 `wget`：`sudo apt install wget`
   可以装上。在有 `curl` 的机器上，`curl -LO` 后接同一个地址也能达到同样
   效果。

2. **检查下载。**在两个文件所在的文件夹中：

   ```sh
   sha256sum -c ahk-v0.9.17-x86_64-linux-gnu.deb.sha256
   ```

   输出必须是 `ahk-v0.9.17-x86_64-linux-gnu.deb: OK`。其他任何结果都说明
   文件不是发布的那一个：请重新下载。

3. **安装：**

   ```sh
   sudo apt install ./ahk-v0.9.17-x86_64-linux-gnu.deb
   ```

   `sudo` 会要求你输入密码。文件名前面的 `./` 告诉 apt 这个文件在你磁盘上，
   而不在仓库里；没有它，apt 会说找不到这个软件包。随后 apt 会显示它即将
   安装的内容——软件包以及它推荐的库——并询问是否继续：按 Enter。

4. **检查它**，做法见[检查是否可用](#检查是否可用)。

## Linux Mint 分步操作：.deb

Linux Mint 的底层是 Ubuntu——Linux Mint 22 由 Ubuntu 24.04 构成，
Linux Mint 21 由 Ubuntu 22.04 构成——而 Linux Mint Debian Edition 是
Debian：它们都用同一个 `.deb`。软件包就是上一节的那个；不同的是到达的
路径，因为在 Mint 上有一半是点鼠标。

Linux Mint 只为 `x86_64` 处理器发布，所以在 Mint 上，要取文件名中带
`x86_64` 的那个文件。

1. **在浏览器中下载。**打开 Firefox（屏幕底部面板的第一个图标），访问：

   https://github.com/danalec/ahk/releases/latest

   展开 **Assets**，依次点击这两个名字：

   ```
   ahk-v0.9.17-x86_64-linux-gnu.deb
   ahk-v0.9.17-x86_64-linux-gnu.deb.sha256
   ```

   每次点击都会保存一个文件。两个文件都进入你的下载文件夹，除非你在浏览器
   里改过，否则它是 `/home/<your name>/Downloads`。

2. **打开终端。**按 `Ctrl+Alt+T`，或打开菜单，进入**附件**，点击**终端**。

3. **进入下载文件夹**：

   ```sh
   cd ~/Downloads
   ```

   `~` 是你的用户文件夹 `/home/<your name>`，所以这与
   `cd /home/<your name>/Downloads` 相同。

4. **确认两个文件都在，且下载完整**：

   ```sh
   ls ahk-*
   sha256sum -c ahk-v0.9.17-x86_64-linux-gnu.deb.sha256
   ```

   第一行列出这两个文件。第二行必须回答
   `ahk-v0.9.17-x86_64-linux-gnu.deb: OK`；其他任何结果都说明下载没有完成，
   在页面上再点一次那个文件即可。

5. **安装软件包**：

   ```sh
   sudo apt install ./ahk-v0.9.17-x86_64-linux-gnu.deb
   ```

   `sudo` 要求的是你登录时用的密码，输入时屏幕上不会显示任何内容：这是
   正常的，输入后按 Enter。随后 apt 会列出它即将安装的内容——软件包以及
   它推荐的库——并以 `Do you want to continue? [Y/n]` 结尾：按 Enter。

6. **在同一个终端里试用**：

   ```sh
   ahk --surface | tail -n 1
   echo 'MsgBox "hello"' | ahk
   ```

   第一条打印一行，统计 runner 所携带的名称数量。第二条运行一段单行脚本，
   并打印一份 JSON 报告，其中 `"output":["hello"]` 是 `MsgBox` 的文本。

7. **运行你自己的脚本。**打开文本编辑器，写下这一行，并把它保存为文档
   文件夹（`/home/<your name>/Documents`）中的 `hello.ahk`：

   ```
   MsgBox "hello from a file"
   ```

   然后运行它：

   ```sh
   ahk ~/Documents/hello.ahk
   ```

   屏幕上的报告会显示 `"output":["hello from a file"]`。

8. **关于菜单。**应用菜单里现在有一个 `ahk` 条目（在菜单里搜索 `ahk`）。
   它会打开一个终端，命令在里面等待你输入脚本，而这并不是你想要的：关掉
   它，像上一步那样在终端里运行脚本。

要更新，用较新版本的文件再做一遍第 1 步与第 5 步。
卸载：`sudo apt remove ahk`。

## Fedora、Red Hat、Rocky Linux、AlmaLinux、CentOS Stream：.rpm

这是 Fedora、Red Hat Enterprise Linux 9 与 10、Rocky Linux 与 AlmaLinux，
以及 CentOS Stream 的软件包。

1. **下载软件包及其校验和**：

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.17/ahk-v0.9.17-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.17/ahk-v0.9.17-x86_64-linux-gnu.rpm.sha256
   ```

2. **检查下载**：

   ```sh
   sha256sum -c ahk-v0.9.17-x86_64-linux-gnu.rpm.sha256
   ```

   输出必须是 `ahk-v0.9.17-x86_64-linux-gnu.rpm: OK`。

3. **安装**：

   ```sh
   sudo dnf install ./ahk-v0.9.17-x86_64-linux-gnu.rpm
   ```

   `sudo` 会要求你输入密码，`dnf` 会询问是否继续：按 `y`，再按 Enter。

4. **检查它**，做法见[检查是否可用](#检查是否可用)。

这个软件包没有用仓库的密钥签名。`dnf` 安装你按路径交给它的软件包时不会
就此询问；能证明文件就是发布的那一个的，是校验和。

## openSUSE Leap 与 Tumbleweed：.rpm

openSUSE 用 `zypper` 安装同一个 `.rpm`。第三步里的两个选项替你表态：
`--allow-unsigned-rpm`，因为除非你明确说明，`zypper` 会拒绝未签名的软件包；
以及 `--recommends`，因为 `zypper` 可以被设置为跳过软件包推荐的内容，而
这个包推荐的内容正是绘制脚本窗口的东西。

1. **下载软件包及其校验和**：

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.17/ahk-v0.9.17-x86_64-linux-gnu.rpm
   wget https://github.com/danalec/ahk/releases/download/v0.9.17/ahk-v0.9.17-x86_64-linux-gnu.rpm.sha256
   ```

2. **检查下载**：

   ```sh
   sha256sum -c ahk-v0.9.17-x86_64-linux-gnu.rpm.sha256
   ```

   输出必须是 `ahk-v0.9.17-x86_64-linux-gnu.rpm: OK`。

3. **安装**：

   ```sh
   sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.17-x86_64-linux-gnu.rpm
   ```

   `sudo` 会要求你输入密码，`zypper` 会显示一份摘要——软件包，以及其中
   带 GTK 的 Python，也就是绘制脚本窗口的东西——并询问是否继续：按 `y`，
   然后按 Enter。

4. **检查它**，做法见[检查是否可用](#检查是否可用)。

这个软件包没有用仓库的密钥签名，而那个选项表示你知道这一点：能证明文件
就是发布的那一个的，是校验和。`--recommends` 在桌面系统上不会改变什么，
那里本来就会遵循推荐；关掉它们的是 openSUSE 的容器镜像，本页就是在这样
的镜像上测量的。

## Arch Linux、Manjaro 与 EndeavourOS：AUR

不需要手动下载任何东西：软件包就在 Arch User Repository 里，名字是
`ahk`，它会取回该版本的压缩包并安装。

不使用 AUR 辅助程序的做法：

```sh
sudo pacman -S --needed git base-devel
git clone https://aur.archlinux.org/ahk.git
cd ahk
makepkg -si
```

`makepkg -si` 构建并安装软件包；它会要求你输入密码，并询问是否继续。

如果你已经在用某个 AUR 辅助程序，它自己的命令安装的是同一个软件包
（`yay` 用 `yay -S ahk`；其他辅助程序的命令各自不同）。

AUR 的软件包把命令安装到 `/usr/bin/ahk`，为脚本绘制窗口与托盘的两个程序
放在二进制旁边，并为它们推荐带 GTK 的 Python：脚本的 `Gui` 需要这两者，
`sudo pacman -S --needed python-gobject gtk3` 可以装上。

AUR 的软件包可能比本页落后一个版本。它的版本在软件包的页面上：
https://aur.archlinux.org/packages/ahk

## 其他任何发行版：便携压缩包

压缩包里带有二进制、它的 `helper/` 文件夹、README 与许可证。它不需要安装
任何东西，也没有任何东西会安装它：你把它解压到自己的文件夹，再把命令链接
到你的路径里。Nix 的用户以及 Linux 上 Homebrew 的用户有各自的做法：README
里有说明。

1. **下载压缩包及其校验和**：

   ```sh
   wget https://github.com/danalec/ahk/releases/download/v0.9.17/ahk-v0.9.17-x86_64-linux-gnu.tar.gz
   wget https://github.com/danalec/ahk/releases/download/v0.9.17/ahk-v0.9.17-x86_64-linux-gnu.tar.gz.sha256
   ```

2. **检查下载**：

   ```sh
   sha256sum -c ahk-v0.9.17-x86_64-linux-gnu.tar.gz.sha256
   ```

3. **解压，并链接命令**：

   ```sh
   mkdir -p ~/.local/opt/ahk ~/.local/bin
   tar -xzf ahk-v0.9.17-x86_64-linux-gnu.tar.gz -C ~/.local/opt/ahk --strip-components=1
   ln -s ../opt/ahk/ahk ~/.local/bin/ahk
   ```

   为脚本绘制窗口与托盘的两个程序在 `~/.local/opt/ahk/helper/` 中，位于
   二进制旁边，runner 就在那里找它们：保持文件夹完整，并链接到二进制而
   不是移动它。

4. **确保命令在你的路径里。**大多数发行版会在你下次登录时把
   `~/.local/bin` 加入路径。要在当前打开的终端里使用它：

   ```sh
   export PATH="$HOME/.local/bin:$PATH"
   ```

5. **检查它**，做法见[检查是否可用](#检查是否可用)。

## 检查是否可用

在终端中：

```sh
ahk --surface | tail -n 1
```

这会打印一行，统计 runner 所携带的语言名称数量，它证明二进制能在你的机器
上运行。

然后运行一段单行脚本：

```sh
echo 'MsgBox "hello"' | ahk
```

引号之间的文本作为脚本输入，runner 会在屏幕上以 JSON 报告作答。报告中
`"output":["hello"]` 是脚本用 `MsgBox` 写出的文本：这条命令运行了一段
AutoHotkey 脚本，报告就是它告诉你发生了什么的方式。
[runner-and-report.md](../../runner-and-report.md) 说明了如何阅读报告的
其他部分。

查看已安装的版本：

```sh
dpkg -l ahk          # Debian, Ubuntu, Linux Mint
rpm -q ahk           # Fedora, RHEL, Rocky, Alma, openSUSE
```

## 更新与卸载

要更新，下载较新版本的软件包并按同样的方式安装：包管理器会替换现有的
版本。

卸载：

```sh
sudo apt remove ahk          # Debian, Ubuntu, Linux Mint
sudo dnf remove ahk          # Fedora, RHEL, Rocky, Alma
sudo zypper remove ahk       # openSUSE
sudo pacman -R ahk           # Arch, Manjaro, EndeavourOS
```

使用便携压缩包时，卸载就是删除文件夹（`rm -r ~/.local/opt/ahk`）和链接
（`rm ~/.local/bin/ahk`）。

## 出问题时怎么办

**`E: Unable to locate package ./ahk-v0.9.17-...`**，或 apt 找不到软件包。
文件名前面少了 `./`，或者终端不在下载文件所在的文件夹（如果文件来自
浏览器，用 `cd ~/Downloads`）。

**`package architecture (amd64) does not match system (arm64)`**，或反过来。
文件是给另一种处理器用的：看看 `uname -m` 回答什么，然后取文件名中带那个
词的文件。

**`nothing provides glibc >= 2.31 needed by ahk`**，或 `dpkg` 说软件包依赖
`libc6 (>= 2.31)` 而它不会被安装。系统的版本比二进制更旧：每一个仍受支持
的发行版都带着它所需的 glibc，更旧的不带。在这样的系统上，办法是 Nix 和
从源码构建，正如 README 所说。

**便携压缩包之后的 `ahk: command not found`。**`~/.local/bin` 不在这个
终端的路径里：`export PATH="$HOME/.local/bin:$PATH"` 这一行可以把它加进去，
而在大多数发行版上，重新登录即可。

**打开窗口的脚本以 `the window helper stopped answering` 中止。**runner
找到了绘制窗口的程序，而该程序无法继续：要么没有图形会话（通过 `ssh` 的
终端，或没有桌面的机器），要么该程序所依赖的库没有安装。后一种情况用
Python 与 GTK 的软件包解决：

```sh
sudo apt install python3-gi gir1.2-gtk-3.0      # Debian, Ubuntu, Linux Mint
sudo dnf install python3-gobject gtk3           # Fedora, RHEL, Rocky, Alma
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.17-x86_64-linux-gnu.rpm   # openSUSE
```

在 openSUSE 上，这条命令就是再安装一次：加上 `--recommends` 会带来带 GTK
的 Python 软件包，它们的名字随发行版的 Python 版本而变（本次测量时，
Leap 16.1 与 Tumbleweed 上是 `python313-gobject`），以及 Python 要查找的
GTK 文件（`typelib-1_0-Gtk-3_0`）。

**脚本以 `a window is a Windows window, and this desktop does not make one`
中止。**二进制是孤立的：应该放在它旁边的 `helper/` 文件夹不在，这发生在
单独把二进制从压缩包里复制出来时。请安装软件包，或把 `helper/` 文件夹
放回二进制旁边。

## 在哪里测量过

下面每个系统上，都在干净的容器中安装了对应的软件包，二进制在其中运行，
两个辅助程序在二进制旁边被找到，包管理器安装了软件包所推荐的内容（带 GTK
的 Python，在 Debian 13、Fedora 43、Rocky Linux 10 与 openSUSE 上检查过）。
在每一个系统上，`ahk --surface` 的回答都是统计 843 个名称的那一行。

| 系统 | 其 glibc | 软件包 |
|---|---|---|
| Debian 12（bookworm）与 13（trixie） | 2.36, 2.41 | .deb |
| Ubuntu 22.04、24.04、25.10 与 26.04 | 2.35, 2.39, 2.42, 2.43 | .deb |
| Linux Mint 22.3（Mint 的镜像，底层是 Ubuntu 24.04） | 2.39 | .deb |
| Fedora 43 | 2.42 | .rpm |
| Rocky Linux 9 与 10、AlmaLinux 10 | 2.34, 2.39, 2.39 | .rpm |
| openSUSE Leap 16.1 与 Tumbleweed | 2.40, 2.44 | .rpm |
| Arch Linux（当前镜像的容器） | 2.44 | AUR 的软件包 `ahk` |

在 Debian 13、Fedora 43 与 Linux Mint 22.3 上，本页的每条命令都按这里的
写法输入过：下载、校验和的检查、安装、`dpkg -l ahk` 或 `rpm -q ahk`、在
命令上输入的脚本与从文件运行的脚本，以及卸载。这些步骤是在没有桌面的
终端里完成的，所以 `ahk --surface` 有回答，单行脚本有回答，绘制窗口的
程序启动了——随后又停了下来，在没有图形会话的地方就是这个样子
（[出问题时怎么办](#出问题时怎么办)）。这些系统上都没有真正画出窗口，
Mint 一节里的点击是它桌面上的点击，而容器没有桌面。

Arch 的做法在干净的 Arch 容器上、针对 AUR 中发布的软件包测量过：对软件包
页面做 `git clone`、`makepkg -si`，安装时回答的是 `ahk 0.9.17-1`，两个辅助
程序在 `/usr/lib/ahk` 下的二进制旁边被找到，二进制也运行了。命令取自
[AUR 的 wiki](https://wiki.archlinux.org/title/Arch_User_Repository)。
这里没有运行 AUR 的辅助程序（`yay -S ahk`），而软件包所列的可选软件包
（`python-gobject`、`gtk3`）在同一个 Arch 上验证过：装上它们，绘制窗口的
程序就能启动。
