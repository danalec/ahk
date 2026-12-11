# 桌面后端

| [English](../desktop-backend.md) | [Español](../es/desktop-backend.md) | [Português (Brasil)](../pt-BR/desktop-backend.md) | [Français](../fr/desktop-backend.md) | [Italiano](../it/desktop-backend.md) | [Polski](../pl/desktop-backend.md) | [Türkçe](../tr/desktop-backend.md) | [Deutsch](../de/desktop-backend.md) | [Русский](../ru/desktop-backend.md) | [日本語](../ja/desktop-backend.md) | [中文（简体）](desktop-backend.md) | [繁體中文](../zh-Hant/desktop-backend.md) | [한국어](../ko/desktop-backend.md) |

Language: 中文（简体）


语言本身不做任何 I/O。脚本对机器所做的一切——敲一个键、移动指针、读取一个
像素、查看一个窗口、读取剪贴板、调用一个库——都经过同一个 trait，而实现它
的 crate 是 `ahk-box`。本文档讲的就是这个实现。

简短版本，也是应当先读的版本：**后端就是一个 Linux 桌面。**它的键盘是
uinput 设备，指针是 uinput 设备，屏幕用 `grim` 读取，对话框用 `zenity`，
声音用 `pactl`。在非 Linux 的主机上，这个 crate 仍然能编译，上面每一个
动作都会回答一个原因——当原语是内核设备时是 `NotLinux`，否则就是原语所
调用的那个程序的失败（`grim failed: sh: line 0: grim: not found`）。它不会
回答一个错误的值，也不会回答 `false`。这种拒绝是诚实的，值得了解，但它是
盒子的回答，而不是另一台主机上脚本的回答：Windows、macOS 与 FreeBSD 有
各自回答自己机器的原生后端（[platforms.md](../../platforms.md)）。

文件、网络（`curl`）与原生调用（主机自己的库）属于程序，而不属于桌面；
在其他主机上，原生后端也回答其余部分。

盒子还承载 **GUI 与菜单**（通过窗口的 GTK 辅助程序）、**会话的对象模型**
（D-Bus，其对象是 `DBusObject`，以及盒子中为只存在于 Windows 的 `ProgID`
提供的访客）、**X11 的消息与事件**，以及**进程内存的读取**
（`/proc/self/mem`）。这些在本文档末尾描述。

## 深入章节

- [能力、输入、窗口、热键与 GUI](../../backend/capabilities.md)——键盘、指针、屏幕、窗口、剪贴板、声音、对话框、文件、网络、设备进程、热键、X11 消息/事件，以及 GTK GUI/菜单
- [原生调用、变量、COM/D-Bus、Wayland/XKB 与内存](../../backend/native-and-ipc.md)——`DllCall`、Win32 库映射、机器与环境变量、原生 COM shim 与 `DBusObject`、通用 XKB/Wayland/AT-SPI2，以及 `/proc/self/mem`
- [windows-backend.md](../../windows-backend.md) 与 [desktop-backend-windows.md](desktop-backend-windows.md)——原生 Windows 后端的细节
- [platforms.md](../../platforms.md)——跨 Linux、Windows、macOS 与 FreeBSD 的平台矩阵

## 十七项能力

`ahk::desktop::Desktop` 是十七个 trait 的总和，自身没有任何方法。桌面后端
实现它拥有的那些，没有实现的方法回退到默认实现；大多数默认实现以一句
“this desktop cannot ...”之类的话拒绝，少数则回答一个不作声明的机器的
空值。

| trait | 用途 | 盒子是否实现 |
| --- | --- | --- |
| `Keyboard` | 输入文本、按下按键、按住按键、读取哪些键被按下。 | 是，用 uinput。 |
| `Pointer` | 点击、移动、按住与释放按键、读取位置、设置速度与延迟。 | 是，用绝对定位的 uinput 指针。 |
| `Screen` | 捕获区域、读取像素、搜索颜色、读取屏幕大小。 | 是，用 `grim`。 |
| `WindowsRead` | 窗口是否处于活动、窗口是否存在、活动窗口的标题。 | 是，通过合成器。 |
| `WindowsChange` | 改变窗口：移动它、写它的标题、让它活动、关闭它。 | 是，通过合成器。 |
| `Processes` | 运行命令、启动程序、读写环境变量。 | 是，通过 `sh -c`。 |
| `Files` | 所有文件、文件夹与 ini 操作，以及工作目录。 | 是，在文件系统上。 |
| `Clipboard` | 读取剪贴板文本、写入剪贴板文本。 | 是，用 `wl-paste` / `wl-copy` 或 `xclip` / `xsel`。 |
| `Timers` | 桌面是否接管定时器。 | 是——而且它并不接管它们。 |
| `Hotkeys` | 注册热键、移除热键、列出热键、询问哪个被触发。 | 是，通过监视键盘。 |
| `Native` | 调用库中的函数。 | 是，用 trampoline。 |
| `Com` | 会话的对象模型：另一程序的对象，以及它的成员。 | 是，用 D-Bus、v1 的 COM shim，以及为 Windows 的 `ProgID` 提供的访客。 |
| `Sound` | 读取与设置音量、读取与设置静音、播放文件、播放音调。 | 是，用 `pactl` 与 `paplay`。 |
| `Machine` | 用户、计算机、shell、文件夹、版本、语言、提升状态、空闲时间。 | 是，来自 Linux 机器。 |
| `Dialogs` | 输入框、文件选择、文件夹选择。 | 是，用 `zenity`。 |
| `Network` | 下载文件。 | 是，用 `curl`。 |
| `Pictures` | 加载图片、在屏幕上寻找图片。 | 是，用 `png` crate 与 `grim`。 |

窗口是两个 trait 而不是一个：`WindowsRead` 向机器提问，`WindowsChange` 向
机器写入。提出问题的名字与执行写入的名字不需要机器同样的能力，而带有其中
一个的主机不必带有另一个。trait `Windows` 是两者的总和，自身没有方法：
它是 `Desktop` 所承载的名字，也是调用者所知道的名字。

拆分背后的设计决定就在 trait 本身：只有键盘没有指针的桌面，只就指针这一点
作说明，而请求指针的脚本会被告知为什么不能有它。没有一刀切的实现，所以
新的实现者要写全十七个，编译器确保没有一个被遗忘。

由此得出的规则是：**机器回答不了的问题以原因失败。**它不回答 `false`，也
不回答零。无法判断正确窗口是否在前的脚本必须停下，因为往错误窗口里打字
的脚本比失败的脚本更糟。

## 平台对照

方言的名称在每个平台上都一样。桌面是唯一不同的东西，而且差别很大。

| 区域 | Linux + Wayland（盒子） | Linux + X11 | FreeBSD | macOS | Windows（本工作站） |
| --- | --- | --- | --- | --- | --- |
| 键盘 | uinput 设备，出现需 4 秒 | 经 Xlib 的 XTEST，或 uinput | 经 Xlib 的 XTEST | CoreGraphics 事件，配合辅助功能 | user32 的 `SendInput`、`WH_JOURNALPLAYBACK`（`SendPlay`）与 `BlockInput` |
| 指针 | 绝对定位的 uinput 设备 | XTEST，遵循服务器的焦点 | XTEST，遵循服务器的焦点 | CoreGraphics 事件，配合辅助功能 | user32 的 `SendInput` |
| 屏幕 | `grim` | 经 Xlib 的 `XGetImage` | 经 Xlib 的 `XGetImage` | `screencapture`；大小与显示器来自 CoreGraphics | `BitBlt` 与 `GetDIBits` |
| 窗口的读取 | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` | Xlib 顶层窗口 | Xlib 顶层窗口 | 列举与 pid 用 `CGWindowListCopyWindowInfo`，文本与控件用辅助功能的子元素 | `EnumWindows` 与 user32 的条件 |
| 脚本自己的窗口 | 窗口的 GTK 辅助程序 | 窗口的 GTK 辅助程序 | 窗口的 GTK 辅助程序 | Mac 的辅助程序（`helper/ahk-gui-mac.py`），使用与盒子辅助程序相同的 JSON-lines | user32 的窗口 |
| 改变他程序的窗口 | 合成器的 IPC，没有 IPC 时就是原因 | Xlib 顶层窗口列表与 EWMH | Xlib 顶层窗口列表与 EWMH | 辅助功能：`AXPosition`、`AXSize`、`AXTitle`、`AXRaise` 以及关闭与缩放按钮 | `EnumWindows` 与 user32 的条件 |
| 剪贴板 | `wl-paste` / `wl-copy` | `xclip` 或 `xsel`，或原因 | `xclip` 或 `xsel` | `pbpaste` / `pbcopy` | user32 的剪贴板 |
| 声音 | `pactl` / `paplay` | 同样的命令 | 主音量与麦克风音量/静音用原生的 `/usr/sbin/mixer`；播放用 `paplay`/`pw-play`/`play`/`aplay` | CoreAudio、AppleScript 混音器、`afplay` | WASAPI 的终结点音量 |
| 对话框 | `zenity` | `zenity` | FreeBSD ports 的 `zenity` / `notify-send` | 选择器用 `osascript`；消息框由窗口的辅助程序绘制，并带上脚本的图标 | shell 的 `IFileDialog` |
| 文件 | 文件系统 | 文件系统 | 文件系统 | 文件系统——可用 | 文件系统——可用 |
| 网络 | `curl` | `curl` | `curl` | `curl`——可用 | `curl`——可用 |
| 热键 | 被监视的 `/dev/input/eventN`（热键、热字串、通过 `EVIOCGRAB` + `/dev/uinput` 的选择性 `InputHook`） | 服务器的 X11 按键 + `/dev/input/eventN` 的选择性 `InputHook` | `XGrabKey` + XInput2（`libXi.so.6` 的 `XI_RawKey*`/`XI_RawButton*`）热字串与钩子键绑定，以及 `XGrabKeyboard` 的选择性 `InputHook` | Carbon `RegisterEventHotKey` + `CGEventTap` 热字串与 `InputHook` | `RegisterHotKey` + `WH_KEYBOARD_LL`/`WH_MOUSE_LL` 的 `InputHook` 与热字串 |
| 原生调用 | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym`——可用，配合机器的 trampoline | `LoadLibraryW` / `GetProcAddress`——可用 |
| Windows 的库 | raven | raven | 拒绝：没有 Windows 的加载器 | 拒绝：没有 Windows 的加载器 | 直接调用；没有 raven |
| 机器 | Linux 机器 | Linux 机器 | 环境 | Unix 机器 | 环境 |
| 图片 | `png` + `grim` | `png` + `XGetImage` | `png` | `png` | 文件用 `png`，屏幕用捕获 |
| 进程的内存 | `/proc/self/mem` | `/proc/self/mem` | 挂载 procfs 之后的 `/proc/self/mem` | `mach_vm_read_overwrite` 与 `mach_vm_write` | `ReadProcessMemory` |
| 对象模型 | shim、D-Bus 与访客 | shim、D-Bus 与访客 | shim 与 D-Bus | 应用的 AppleScript | COM |

后端是同一组十七个 trait 的三个实现：

- `LabDesktop`，位于 `ahk-box::desktop` 及其同级模块，是 uinput/Wayland 的
  那个。它是 runner 默认创建的，在哪里都能编译，在 Linux 上可用。
- `X11Desktop`，位于 `ahk-box::x11`，是 X11 的那个。它的编译被限定在
  Linux 与 FreeBSD，当 Xlib 与 XTEST 的符号能解析时，通过
  `AHK_DESKTOP=x11` 选择它。它是增量的：选中它时，`desktop.rs` 中没有任何
  东西改变行为。
- `WindowsDesktop`，位于 `ahk-box::windows`，是 Windows 的那个。它的编译
  被限定在 Windows，在那里 runner 仅凭目标就会创建它
  （`crates/ahk-cli/src/main.rs:154-171`）：没有开关可以选它，因为那里没有
  Linux 桌面可选。它的方案在 [`windows-backend.md`](../../windows-backend.md)。

Mac 的桌面是盒子的 `LabDesktop` 加上 macOS 的分支：剪贴板、屏幕、对话框、
播放声音与打开文件都经过系统的工具，而键盘、指针与显示器是机器的
CoreGraphics（`ahk-box::macos::desktop`）。没有获得许可去投递事件的进程会
以辅助功能权限之名拒绝，它按住的键在运行结束时被放开。会话的窗口与他程序
窗口的控件来自 `ahk-box::macos::windows` 与 `ahk-box::macos::accessibility`，
热键（Carbon `RegisterEventHotKey`）、热字串（`CGEventTap` +
`CGEventKeyboardGetUnicodeString`）与实时 `InputHook`（`CGEventTap`）来自
`ahk-box::macos::hotkeys`，声音来自 `ahk-box::macos::sound`，应用自动化来自
`ahk-box::macos::applescript`，进程内存来自
`mach_vm_read_overwrite`/`mach_vm_write`，脚本的 GUI 与弹出菜单来自 PyObjC
辅助程序（`helper/ahk-gui-mac.py`）。没有获得许可去投递事件或读取屏幕的
进程，会以权限之名拒绝，它按住的键、按钮与热键在运行结束时被释放。他程序
窗口的消息、文件夹的保存/命名选择器、AppleScript 的对象接口以及 macOS GUI
辅助程序的每一项操作（`64/64`，0 项被拒绝）现在都已跟上；仍然以机器的
原因拒绝的，是他程序窗口上的置顶/透明度/区域（Mac 的辅助功能没有这类
属性）。

FreeBSD 的桌面是 `ahk-box::x11` 的 `X11Desktop`，在那里它是默认的
（`ahk-box::freebsd`）：FreeBSD 没有 uinput 设备，而 runner 不会在键盘拒绝
的桌面上启动。两个桌面是分开的：它们唯一共享的代码是 `ahk-box::bsd`，即
这两台机器真正共有的少数数据层原语（`ps` 输出的进程表、`sockaddr` 的 BSD
布局、`O_NONBLOCK` 的编号）。那个模块就是共享的全部，每个桌面都指明自己从
它那里取用什么，以便两者可以再通过删除一个文件而分开。

名称在每个平台上都是 v2 的名称；本树的桌面是 Linux 的那个，而 Windows 的
那个回答脚本所运行的机器的那些问题。

FreeBSD 是这个 crate 提到的另一台主机：它没有 `/dev/uinput`，所以它是
X11 后端，仅此而已。

### “失败”究竟指什么

主机不具备的能力不会回答 `false`，也不会回答零。它以一句话回答 `Err`，
运行期把它变成报告的 `error`。脚本可以用 `try` 捕获它，客户端则从 `error`
中读出它。

在任何主机上都不算失败的一件事，是答案确实是“否”的问题：不存在的窗口是
`Absent`，`WinExist` 回答 0；不存在的文件是空文本。“否”与“无法判断”之间
的区别正是 `WindowAnswer` 枚举的全部要点，也是 Wayland 会话上的焦点检查是
一个像素而不是窗口标题的原因。

## 操作真实的桌面

这个运行期的脚本会做一个人会做的事：

- 它把按键打给拥有焦点的一切；
- 它移动真实的指针，点击真实的东西；
- 它可以启动程序，而程序在脚本结束后仍然运行；
- 它可以写剪贴板，而剪贴板与一切共享；
- 它可以设置机器的音量；
- 它可以向用户提问，并等待回答。

三个习惯使这一切安全。

**运行之前先读脚本。**没有沙箱，也没有权限提示：在终端里打出
`Send "rm -rf"` 就等于一个人亲手打出它。来自别处的脚本，是先要读一遍的
脚本。

**记住紧急停止。**这次运行可以从外部通过 pid 文件停止，pid 文件在
[运行器与报告](../../runner-and-report.md#the-pid-file-and-the-emergency-stop)
中有说明。`--timeout` 标志与步数上限是运行期内部的边界，而它们都不能停下
一个已经变慢的语句。

**检查焦点，不要假定它。**往错误窗口里打字的脚本比失败的脚本更糟。无论
桌面是什么都可用的，是三种读数：`MouseGetPos`、`PixelGetColor` 与
`PixelSearch`，它们从合成器绘制的画面中读取。`WinActive` 与 `WinExist` 是
窗口层面的问题，而在不公布焦点的合成器上，答案是原因，不是猜测。

第一次使用键盘与指针各需四秒，因为合成器必须接纳该设备。只点击一次并读取
一个像素的脚本要花九秒，这不是退步：这是设备是真实设备的代价。

---
