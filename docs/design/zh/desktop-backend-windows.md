# Windows 机器的桌面后端

| [English](../desktop-backend-windows.md) | [Español](../es/desktop-backend-windows.md) | [Português (Brasil)](../pt-BR/desktop-backend-windows.md) | [Français](../fr/desktop-backend-windows.md) | [Italiano](../it/desktop-backend-windows.md) | [Polski](../pl/desktop-backend-windows.md) | [Türkçe](../tr/desktop-backend-windows.md) | [Deutsch](../de/desktop-backend-windows.md) | [Русский](../ru/desktop-backend-windows.md) | [日本語](../ja/desktop-backend-windows.md) | [中文（简体）](desktop-backend-windows.md) | [繁體中文](../zh-Hant/desktop-backend-windows.md) | [한국어](../ko/desktop-backend-windows.md) |

Language: 中文（简体）


Windows 机器的桌面后端位于 crate `ahk-box` 中，文件夹是
`crates/ahk-box/src/windows/`。crate `ahk-box` 是本树的盒子（box）：回答
机器问题的后端都住在里面，Windows 的那个与实验室的那个（`x11.rs`）住在
一起。

桌面后端实现 crate `ahk` 的十七个 trait：`Machine`、`WindowsRead`、
`WindowsChange`、`Keyboard`、`Pointer`、`Screen`、`Processes`、`Files`、
`Clipboard`、`Timers`、`Hotkeys`、`Native`、`Com`、`Sound`、`Dialogs`、
`Network` 与 `Pictures`。它们的总和是 trait `Desktop`，脚本通过它与机器
对话。

后端的度量就是源码本身：

```
python scripts/what-windows-refuses.py
```

它读取 crate `ahk` 的 trait 与 Windows 机器的桌面后端，并说明有多少方法被
实现、哪些没有。本树这台机器的答案：**397 个中的 391 个**。

## 每项能力回答什么

| 能力 | 它回答什么 |
| --- | --- |
| `Machine` | 用户的名称、计算机的名称、shell 的名称、程序的路径、系统的版本、用户的语言、机器的文件夹、程序的文件夹、Windows 的文件夹、驱动器及其卷标与序列号、注册表、空闲时间、线程数、托盘图标 |
| `Windows` | 窗口的标题、它们的类、它们的位置、它们的大小、某个窗口的进程、焦点窗口、某个位置上的窗口、某个窗口是否启用、某个窗口是否置顶、窗口的控件、脚本自己的窗口 |
| `Keyboard` | 输入文本、按下按键、按键状态、锁定键状态、锁定键指示灯、键盘布局 |
| `Pointer` | 点击、按键、移动、指针位置、光标形状、指针的裁剪 |
| `Screen` | 屏幕捕获、像素颜色、屏幕大小、它的缩放比例、显示器及其工作区、正在移动的窗口、机器的提示 |
| `Processes` | 进程家族、运行程序、启动程序、让脚本向其中写入的运行、机器的环境 |
| `Files` | 读取、写入、复制、移动、删除、文件夹、属性、时间、`.ini`、文件列表、路径、回收站、快捷方式 |
| `Clipboard` | 机器上文本的读取与写入 |
| `Timers` | 定时器是树自己的：桌面后端不接管它们 |
| `Hotkeys` | 注册键组合，以及哪些被触发 |
| `Native` | 调用机器上某个库的函数 |
| `Com` | 机器注册表中的类、它所创建的对象、这些对象的接口、它们的值，以及其中一个的方法 |
| `Sound` | 蜂鸣、播放文件、声音设备的名称、某个设备的音量以及是否静音；这些设备是机器的 COM |
| `Dialogs` | 脚本的输入框；文件选择器是机器的 shell |
| `Network` | 机器的地址与文件下载 |
| `Pictures` | 加载图片，以及在屏幕上搜索图片 |

## 测量

没有测量的规则只是意见。以下是本树这台机器上的测量，后端的回答以它们为
依据：

- **机器上的通用控件没有回答。**树视图的类是机器给的那个——
  `SysTreeView32`——而它的消息没有回答：机器的失败编号是 6。列表视图
  （`SysListView32`）与选项卡（`SysTabControl32`）也是如此。系统库自带的
  控件——按钮、编辑框、列表框与组合框——有回答，脚本的树就是用它们构建的。

- **机器会创建 COM 的类。**文件选择器的类在机器的注册表中——
  `HKEY_CLASSES_ROOT\CLSID\{DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7}`——机器
  能创建它，另存为的选择器也能（`{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}`）。
  本树在很长一段时间里用编号 `0x80040154`（REGDB_E_CLASSNOTREG）拒绝这
  两个，而这是本树自己的拒绝：类编号的第十个字节是 `0x1A`，而机器上是
  `0xA1`。这些字节是在 `comdlg32.dll` 自己的类表中测得的，文件选择器的类
  在其中是四个里的第一个。

- **COM 的套间属于线程。**本树曾用编号 `0x800401F0`
  （CO_E_NOTINITIALIZED）拒绝，因为它为整个程序只取一次套间，而且是在
  创建对象的那个线程之外的线程里取的。套间由请求它的线程获取，
  `0x800401F0` 的拒绝已经消失（在本树的机器上测得）。

- **程序的架构不是 COM 拒绝的原因。**三十二位程序与六十四位程序用同样的
  编号拒绝同样的类，而机器在 C 程序、Rust 程序与 C# 程序中都以同样的方式
  拒绝它们：起决定作用的是类的编号，而不是架构（在本树的机器上测得）。

- **机器会创建它自己的 shell 的类。**类 `CLSID_Shell`
  （`{13709620-C279-11CE-A49E-4445-5354-0000}`，即 *Shell Automation
  Service*）在机器的注册表中，普通程序就能创建它。本树把这个编号的两个
  字节搞错了——最后四个中的第五与第六个是 `0x35, 0x40`，而机器上是
  `0x53, 0x54`——机器因此用编号 `0x80040154` 拒绝它。本树的字节是照注册表
  键的*名称*（`{13709620-C279-11CE-A49E-444553540000}`）读的，而名称是
  文本：对它的转录是本树自己的事，机器则把真相保存在它的表里。

- **shell 的类表才是真相所在。**机器的 `shell32.dll` 有一张它所提供的类
  表，shell 的类是其中第三十四个。对机器 `DllGetClassObject` 的反编译
  （用 kuna）说明了那张表如何读取：每个条目在 `+0x10` 处有指向其编号的
  指针，比较是逐字节的。第三十四个条目的内容是
  `20 96 70 13 79 C2 CE 11 A4 9E 44 45 53 54 00 00`——这就是程序交出表里
  的编号、而不是自己编的编号时，机器给出的答案。

- **机器上的快捷方式由机器的 shell 创建。**链接的类由机器的 `shell32.dll`
  提供给普通程序，shell 创建的文件由机器带着交给它的字段读回（在本树的
  机器上测得）。

- **声音设备是机器的 COM，这台机器有六个播放设备与六个录音设备**（在本树
  的机器上测得）。它们的类是 *MMDeviceEnumerator class*——
  `HKEY_CLASSES_ROOT\CLSID\{BCDE0395-E52F-467C-8E3D-C4579291692E}`——机器
  能创建它。设备的名称是它的 `PKEY_Device_FriendlyName` 属性
  （“Speakers”、“Microphone”、“Realtek Digital Output”），它的音量与静音
  是 `IAudioEndpointVolume` 的主音量。

- **设备数量来自调用者给出的位置。**`IMMDeviceCollection::GetCount` 返回
  一个机器的编号，并把数量写到调用者的位置；本树曾把它当作直接返回数量的
  方法来调用，于是机器把数量写到不知何处——本树读到一个空无的编号，便判定
  调用链断了（在本树的机器上测得）。

- **设备的形态是 v2.0.33 的那一种。**空名称表示系统设备，数字表示设备在
  机器全部设备列表中的位置，名称则匹配第一个以它为前缀的设备——v2 的比较
  是前缀比较，且不区分大小写。这一形态是在 v2.0.33 的源码中读到的（参考树
  的 `source/lib/sound.cpp`），本树照它执行。

- **一次打开许多设备的音量会让机器的声音卡顿。**一个设备的音量是声音服务
  的活儿，十二个一起就会卡顿（在本树的机器上测得）。
  设备是惰性的：名称在被询问时才读取，音量在被询问时才打开。

- **遍历注册表的类要花 130 ms，而本树曾为每个类遍历一次。**类树有 8016
  个键。测试会在多个线程中一次请求它许多次，机器便卡顿。现在遍历只做一
  次，并且放在锁后面：第一次查找花 214 ms，其余的花纳秒（在本树的机器上
  测得）。

- **机器创建 COM 对象，而这些类是它注册表中的类。**类是 `ProgID` 或
  `CLSID` 的文本，接口是 `IID` 的文本——脚本不说时就是 `IDispatch`。编号
  都从机器读取，从不手写（在本树的机器上测得）。

- **失败的措辞就是 `FormatMessage` 的措辞。**v2 写出编号与机器的措辞，
  本树写出的相同：`0x80070057` 是 "The parameter is incorrect."，
  `0x80040154` 是 "Class not registered"（在本树的机器上测得）。

- **对象的方法按它在表中的位置调用。**只有对象一个参数的方法就是
  `AddRef`——表中的第二个——它返回引用的数量（在本树的机器上测得）。

- **声音设备的接口是一个指针，机器没有时为零。**`SoundGetInterface` 询问
  设备的 `QueryInterface`，机器拒绝时再询问它的 `Activate`；答案是那个
  指针，接口不存在时为零（在本树的机器上测得）。

- **对象的类与接口来自机器。**`ComObjType` 向 `IDispatch` 的类型信息询问
  `Name` 与 `IID`，并为 `Class` 与 `CLSID` 询问类的信息（由机器的类型库
  提供）（在本树的机器上测得）。`Scripting.FileSystemObject` 的对象带有
  接口 `{2A0B9D10-4B87-11D3-A97A-00104B365C9F}` 与类
  `{0D43FE01-F093-11CF-8940-00A0C9054228}`，两个都是这台机器注册表中的
  编号。

- **对象的成员就是机器的 `IDispatch`。**名称交给 `GetIDsOfNames`，编号
  交给 `Invoke`；参数是反序传来的——最后一个在前——写入则用值为负三的
  `DISPID_PROPERTYPUT` 指明它的值。答案是机器留下的 `VARIANT`，它的内存
  归机器所有（在本树的机器上测得：`o.readyState` 给出四，
  `o.async := true` 回给一，`o.loadXML` 给出一）。空的 `DISPPARAMS` 会让
  `MSXML2.DOMDocument` 倒下：即使没有参数，机器也要一个真实的。

- **对象的事件把脚本带到机器的调用处。**`ComObjConnect` 在机器的类型库中
  遍历对象的类，取标志为 default 与 source 的那个实现——一和二，三——，
  找到该接口编号的连接点，并把 `sink` 交给它的 `Advise`。`sink` 是在堆上
  创建的 `IDispatch`；它的 `Invoke` 从事件接口的类型信息中取出成员名称，
  把事件放进队列，桌面后端在脚本语句之间以及 `Sleep` 内部读取该队列。
  在本树的机器上端到端测得：`MSXML2.DOMDocument` 的对象向 `sink` 触发
  `onreadystatechange`，脚本的函数 `Eonreadystatechange` 随之运行——连接的
  prefix 加上成员名称——事件源对象作为它的参数。机器要求 `sink` 回答事件
  接口、类型的计数一，以及它们的类型信息：只要这些被拒绝，对象就什么也不
  调用。本树在读取表中的一个方法时少了一层解引用——它把对象的字段当成了
  方法的地址——机器的事件就此无声地丢失。

- **连接的接口编号是这台机器的，不是头文件里的。**机器的注册表把
  `{B196B283-...}` 命名为 `IProvideClassInfo`，`{B196B284-...}` 命名为
  `IConnectionPointContainer`，`{B196B286-...}` 命名为
  `IConnectionPoint`，而机器的对象对 `QueryInterface` 回答这些编号（在本树
  的机器上测得）。本树从机器读取它们；
  它凭记忆手写的那些编号属于另一个家族，机器全部拒绝。
- **系统的版本**是 `10.0.26300`，计算机的名称是 `RAPHAEL`：runner 真实地
  回答了这台机器。

- **指针的速度与延迟是脚本的设置。**`SetDefaultMouseSpeed` 与
  `SetMouseDelay` 承载 v2.0.33 源码中的 `g->DefaultMouseSpeed` 与
  `g->MouseDelay`，本树保持一致：本树的机器用 `SendInput` 发送，而源码说
  `SendInput` 忽略这两项设置——"Mouse speed (aSpeed) is ignored for
  SendInput/Play mode: the mouse always moves instantaneously"，以及
  `DoMouseDelay()` "Inserts delay for all modes except SendInput, for which
  it does nothing"（`source/keyboard_mouse.cpp`）。在本树的机器上测得
  `SetDefaultMouseSpeed(5)` 返回 `2`，`SetMouseDelay(20)` 返回 `10`——都是
  v2 的默认值——而速度为 3 的 `MouseMove` 会立刻移动。

- **驱动器的卷标由机器写入。**`DriveSetLabel` 是驱动器根目录的
  `SetVolumeLabelW`，空卷标就是文本的空指针——机器撤销卷标的方式。在本树
  的机器上测得：不存在的驱动器会用它的话回答："(3) The system cannot find
  the path specified."

## 带原因的拒绝

本树的规则：拒绝要带原因，绝不用 `false`。

剩下的拒绝有五个，每一个都说明缺什么：

- `WindowsRead` 的 `control_get_items` 与 `control_get_choice`，以及
  `WindowsChange` 的 `control_choose_index`——他程序窗口中列表形状的控件
  返回空项，而不是它的项；
- `WindowsChange` 的 `menu_add_rtl` 与 `menu_show_wait`——从右到左菜单的
  这两个操作尚未写出。

游戏杆已跟上：它的状态来自 `winmm.dll`（`joyGetPosEx`），而 `winmm` 不
认识的控制器——现代手柄的错误 165——通过 `XInputGetState`
（`xinput1_4.dll`、`xinput1_3.dll`、`xinput9_1_0.dll`）读取。两者都不是的
那种返回空文本。

机器的提示、邮件与驱动器都已跟上：`tooltip_show` 创建自己的窗口，
`send_mail` 通过 `TcpStream` 说 SMTP，`drive_eject`/`lock`/`unlock`/
`retract` 走 `DeviceIoControl`。

## 底线

- 本树的机器是 Windows 11（版本 `10.0.26300`）。
- CI 的关卡为三十二位 Windows（`i686-pc-windows-msvc`）构建整个工作区，
  Linux 盒子的关卡运行本树的测试、clippy 与格式检查。
- runner 与桌面后端的测试都带上版本六的通用控件清单：旧版的树视图只会说
  旧的语言，而脚本的文本是宽字符的。清单在 `ahk.manifest`，runner 与桌面
  后端的构建脚本把它交给 Microsoft 的链接器。
