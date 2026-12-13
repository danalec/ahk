# 用 Rust 直接编译主线 `ahk2exe`

| [English](../ahk2exe-design.md) | [Español](../es/ahk2exe-design.md) | [Português (Brasil)](../pt-BR/ahk2exe-design.md) | [Français](../fr/ahk2exe-design.md) | [Italiano](../it/ahk2exe-design.md) | [Polski](../pl/ahk2exe-design.md) | [Türkçe](../tr/ahk2exe-design.md) | [Deutsch](../de/ahk2exe-design.md) | [Русский](../ru/ahk2exe-design.md) | [日本語](../ja/ahk2exe-design.md) | [中文（简体）](ahk2exe-design.md) | [繁體中文](../zh-Hant/ahk2exe-design.md) | [한국어](../ko/ahk2exe-design.md) |

Language: 中文（简体）


本文档规定了一个 Rust 原生的 `ahk2exe` 编译器与打包器的设计
（`crates/ahk-exe`，通过 `ahk --compile` 或独立的 `ahk2exe` 二进制调用），
面向**主线 AutoHotkey（v2.0.33 与 v1.1.37.02）**。

主要目标是用单一 Rust 工具链取代旧的 `Ahk2Exe.ahk` 脚本与外部 `.bin` 存根
流水线，把主线 AutoHotkey 脚本直接编译成可在 Windows、Linux、macOS 与
FreeBSD 上独立运行的原生可执行文件——同时支持 **Rust 直接 AOT 编译**
（用 `rustc`/`cargo` 构建、经特性裁剪的原生二进制）与**即时纯 Rust 打包**
（零工具链的单文件二进制）。

> **范围说明。**第 1 至第 5 节的一切都面向**主线 AutoHotkey v2.0.33 与
> v1.1.37.02**（`--dialect=v2` 与 `--dialect=v1`，外加 `v2.1` 与 `ks`）。
> 可选的 AHK_H 打包扩展（`ResDllCreate`、`BinRun`、`DynaRun`、`LIB\*.AHK`
> 内嵌）在 [§6](#6-共享-pe-基础设施与可选的-ahk_h-扩展) 中简要说明，以便
> 它们复用同样的 PE 与进程原语，而不渗入主线方言。

---

## 1 现状与动机

本树已经带有一个最小打包器，位于
[`crates/ahk-cli/src/compile.rs`](../../../crates/ahk-cli/src/compile.rs)：
`ahk --compile script.ahk` 解析 `#Include` 指令，复制正在运行的 `ahk` 可执行
文件，并追加一段尾部（`\n;ahk-compiled-script-v1\n` + 名称 + 源码）。启动时，
`ahk` 扫描自身以寻找该尾部，并执行内嵌的脚本。

这个原型证明了独立交付可行，但缺少主线 `ahk2exe` 用户所期待的东西：

1. **没有 Rust 直接 AOT 编译**——即使是一个五行的无头小工具，每个编译产物
   也带着整个 `ahk-cli` 运行时（MCP 服务器、Window Spy、所有方言、
   GUI/COM/FFI/声音后端）。
2. **没有 `A_IsCompiled` / `FileInstall` 内嵌**——`FileInstall` 无法从编译
   产物中取出随包资源，而编译出的可执行文件仍会解析 runner 的命令行标志，
   而不是把每个参数转发给 `A_Args` / `%1%..%n%`。
3. **没有 `;@Ahk2Exe-*` 编译指令**——图标（`SetMainIcon`）、版本信息
   （`SetVersion`、`SetDescription`、`SetCompanyName`、`SetCopyright`）、
   自定义资源（`AddResource`）、清单选项（`UpdateManifest`）、子系统切换
   （`ConsoleApp`）以及条件编译块（`IgnoreBegin`/`IgnoreEnd`）都被忽略。
4. **没有原生 Windows PE 资源注入**——Windows 资源管理器图标、版本属性、
   UAC 清单与 `>AUTOHOTKEY SCRIPT<` 位于 PE 的 `.rsrc` 节中，而不在追加的
   文件尾部。

---

## 2 架构概览

`crates/ahk-exe` 分为**共享的主线前端**与**两个可互换的后端**（模式 A 与
模式 B）：

```text
  script.ahk (+ #Include / Lib\ / FileInstall assets / ;@Ahk2Exe-* directives)
                                     │
                                     ▼
  ┌──────────────────────────────────────────────────────────────────────┐
  │                 crates/ahk-exe :: Mainline Frontend                  │
  │  1. Dialect detection (#Requires / --dialect=v2|v1|v2.1|ks)          │
  │  2. Directive scanner (mainline ;@Ahk2Exe-* comments & Ignore blocks)│
  │  3. Static #Include / #IncludeAgain / Lib\ resolver                  │
  │  4. AST parse (crates/ahk::parse_with) & capability analysis         │
  │  5. Static FileInstall & AddResource asset collector                 │
  └───────────────────┬──────────────────────────────┬───────────────────┘
                      │                              │
        --mode=aot    ▼                --mode=pack   ▼
  ┌───────────────────────────────────┐ ┌────────────────────────────────┐
  │  Mode A: Direct Rust AOT Backend  │ │  Mode B: Pure-Rust Packer      │
  │  • Generates tiny Rust main crate │ │  • Zero rustc/cargo required   │
  │  • Tree-shakes Cargo features     │ │  • Copies prebuilt runner stub │
  │    from AST capability graph      │ │  • Windows PE: rewrites .rsrc  │
  │  • Embeds script, FileInstall &   │ │    (>AUTOHOTKEY SCRIPT<, icon, │
  │    resources via include_bytes!   │ │    version info, manifest)     │
  │  • Emits Windows .rc/res + LTO    │ │  • Unix ELF/Mach-O: appends    │
  │  • Invokes cargo/rustc directly   │ │    checksummed Bundle v2 tail  │
  └───────────────────────────────────┘ └────────────────────────────────┘
```

### 选择模式

| 判据 | 模式 A（`--mode=aot`，Rust 直接编译） | 模式 B（`--mode=pack`，纯 Rust 打包） |
|---|---|---|
| 所需构建工具链 | `rustc` + `cargo`（目标的 std/链接器） | 无（凡能运行 `ahk` 的地方都可用） |
| 构建延迟 | 秒级（工作区依赖已缓存） | 毫秒级（< 50 ms） |
| 二进制大小 | 最小（仅用到的特性 + LTO + strip） | 基础 runner 存根 + 载荷的大小 |
| 启动延迟 | 最快（可选预编译 AST/IR，零无用初始化） | 快（只读一次内嵌载荷） |
| 交叉编译 | 任何已安装的 Rust 目标三元组 | 在给出 Windows 基础存根的前提下，可从 Linux/macOS 交叉打包 Windows PE `.exe` |
| 最适合 | 发行用二进制、小型 CLI、加固发布 | 本地即时构建、没有 Rust 的 CI、快速迭代 |

命令行在明确要求时（或在 `ahk2exe` 以 AOT 工具链集成方式构建时）默认使用
`--mode=aot`；当传入 `--mode=pack` 或没有 Rust 工具链时，则干净地回退到
`--mode=pack`。

---

## 3 主线前端（`crates/ahk-exe`）

### 3.1 命令行接口（与主线 `Ahk2Exe` 兼容）

同时接受传统的 `Ahk2Exe` 开关与现代的 `ahk` 标志：

- `/in <script.ahk>`（或位置参数 `<script.ahk>`）——输入脚本。
- `/out <target.exe>`（或 `-o <path>`）——输出可执行文件路径。
- `/icon <app.ico>`（或 `--icon <path>`）——主可执行文件图标。
- `/base <base.exe>`（或 `/bin <base.bin>`）——模式 B 打包所用的基础存根。
- `/compress 0|1|2`——载荷压缩（模式 B 的包压缩 / 可选的外部打包器挂钩；
  `0` = 不压缩，`1` = 包内 deflate/zlib）。
- `/silent [verbose]`——抑制交互对话框，并把诊断信息打印到 stderr。
- `--dialect=v2|v1|v2.1|ks`——覆盖 `#Requires` 的自动检测。
- `--mode=aot|pack`——选择 Rust 直接 AOT 编译或纯 Rust 打包。
- `--target=<triple>`——模式 A 的目标三元组（或模式 B 的存根匹配查找）。
- `--console`——强制使用控制台子系统（等价于 `;@Ahk2Exe-ConsoleApp`）。

### 3.2 `;@Ahk2Exe-*` 指令支持

前端在最终打包之前扫描注释，遵循主线 AutoHotkey 的编译指令：

| 指令 | 在 `crates/ahk-exe` 中的主线语义 |
|---|---|
| `;@Ahk2Exe-IgnoreBegin` / `;@Ahk2Exe-IgnoreEnd` | 编译时剔除被包含的行（只在未编译运行时出现）。 |
| `;@Ahk2Exe-Keep` | 只在编译产物中取消后续一行的注释。 |
| `;@Ahk2Exe-SetMainIcon [file.ico]` | 设置主 `RT_GROUP_ICON` / `RT_ICON`（Windows），或包元数据（Unix）。 |
| `;@Ahk2Exe-ConsoleApp` | 把 Windows 子系统从 `windows` 切到 `console`（模式 A 省略 `#![windows_subsystem]`；模式 B 把 `OptionalHeader.Subsystem` 从 `2` 改为 `3`）。 |
| `;@Ahk2Exe-AddResource [*type] file [, name]` | 把额外资源内嵌进 `.rsrc`（Windows）与包表（跨平台）。 |
| `;@Ahk2Exe-SetName`, `SetDescription`, `SetVersion` / `SetFileVersion`, `SetProductVersion`, `SetCopyright`, `SetCompanyName`, `SetOrigFilename`, `SetInternalName`, `SetLegalTrademarks`, `SetProp` | 填充 Windows 的 `VS_VERSIONINFO`（`RT_VERSION`）资源与编译元数据。 |
| `;@Ahk2Exe-UpdateManifest [requireAdmin] [, name] [, version] [, uiAccess]` | 生成或修补 `RT_MANIFEST`（PerMonitorV2 DPI + 通用控件 v6 + UAC 执行级别）。 |
| `;@Ahk2Exe-Bin` / `;@Ahk2Exe-Base` | 选择基础存根（模式 B）或目标架构提示（模式 A）。 |
| `;@Ahk2Exe-Let Name = Value` / `;@Ahk2Exe-Obey` | 为版本/路径指令做编译期变量替换（`%U_Name%`）。 |
| `;@Ahk2Exe-PostExec cmd` | 可选的构建后命令（对不可信脚本按需启用 / 在 `--no-post-exec` 下禁用）。 |

### 3.3 `#Include`、标准 `Lib\` 与静态 `FileInstall`

1. **包含与库打包**：扩展
   [`crates/ahk-cli/src/includes.rs`](../../../crates/ahk-cli/src/includes.rs)，
   按官方优先级顺序内联 `#Include`、`#IncludeAgain` 以及来自三个主线
   AutoHotkey 库文件夹（`A_ScriptDir\Lib\`、`My Documents\AutoHotkey\Lib\`
   与 `A_AhkDir\Lib\`）的自动包含函数，同时保留 `#Include` 的行映射，以便
   运行期错误行号准确。
2. **静态 `FileInstall` 收集**：遍历解析后的 AST（`crates/ahk`），找出每个
   `FileInstall(Source, Dest [, Overwrite])` 调用（v2）或
   `FileInstall, Source, Dest [, Overwrite]` 命令（v1）。遵循主线
   AutoHotkey 的规则：
   - `Source` 必须是编译期常量字符串（`Source` 中的变量会被诊断为编译期
     错误，与官方 `Ahk2Exe` 一致）。
   - 每个不重复的 `Source` 路径相对于声明它的脚本所在目录解析，在编译期
     读取一次，并以规范键存入编译产物中的包。

---

## 4 模式 A：Rust 直接 AOT 编译

模式 A 把主线 AutoHotkey 脚本直接变成原生 Rust 二进制——不复制 `.bin`
存根，也不链接无用的子系统。

### 4.1 由 AST 驱动的 Cargo 特性裁剪

在生成 Rust 入口点之前，前端对解析出的 `Vec<Stmt>` 做一次快速的静态分析，
计算出一个 `CapabilitySet`：

| `crates/ahk` / `crates/ahk-box` 中的特性开关 | 当脚本使用……时启用 |
|---|---|
| `dialect-v1` / `dialect-v2` / `dialect-v21` / `dialect-ks` | 与检测到的方言匹配（默认只编译单个目标方言）。 |
| `gui` | `Gui`, `Menu`, `MsgBox`, `InputBox`, `FileSelect`, `DirSelect`, `ToolTip`, `TrayTip`, `Progress`, `SplashTextOn`. |
| `input` | `Send*`, `Click`, `Mouse*`, `HotKey`, `Hotstring`, `InputHook`, `GetKeyState`, hotkey/hotstring labels. |
| `windows` | `Win*`, `Control*`, `Monitor*`, `Pixel*`, `ImageSearch`. |
| `com` | `ComObject`, `ComObj*`, `ComValue`, `ComCall`. |
| `ffi` | `DllCall`, `CallbackCreate`, `NumGet`/`NumPut` external pointer calls. |
| `network` | `Download`. |
| `sound` | `SoundBeep`, `SoundPlay`, `SoundGet*`, `SoundSet*`. |
| `crypto-zip` | 压缩或哈希扩展（普通主线脚本下禁用）。 |

如果脚本使用动态调用语法（`%name%(...)` 或对内置项做反射），分析器会保守
地启用完整的主线方言表面，使运行期行为永不失效。

### 4.2 生成的 Rust crate 布局

模式 A 在用户的缓存文件夹下写一个确定性的构建目录（跨编译复用 Cargo 的
增量产物缓存，因此同一特性集的重建只需几秒即可完成链接）：

```text
<cache>/ahk2exe/<hash>/
├── Cargo.toml            # path dep on workspace crates/ahk + crates/ahk-box with tree-shaken features
├── build.rs              # (Windows target) embeds compiled .res (RT_ICON, RT_VERSION, RT_MANIFEST)
└── src/
    ├── main.rs           # minimal entrypoint: constructs CompiledBundle, starts Desktop, runs Runtime
    └── bundle.rs         # static SCRIPT, DIALECT, FILE_INSTALLS (include_bytes!), RESOURCES (include_bytes!)
```

生成的 `main.rs` 的关键属性：

- **子系统控制**：除非 `;@Ahk2Exe-ConsoleApp` 或 `--console` 生效，否则生成
  `#![cfg_attr(windows, windows_subsystem = "windows")]`。
- **零 runner 命令行开销**：跳过 `--mcp`、`--spy`、`--surface`、`--compile`
  与 `--check`；`argv[0]` 之后的每个操作系统命令行参数都直接进入
  `Runtime::with_args(...)`（`A_Args` / `%1%..%n%`）。
- **预解析或内嵌源码的脚本**：
  - **阶段 1（立即可用）**：通过 `include_str!` 内嵌预处理后的 UTF-8 脚本
    源码（或通过 `include_bytes!` 内嵌压缩后的字节），启动时由
    `ahk::parse_with` 解析一次。
  - **阶段 2（序列化 AST）**：在编译期把解析出的 `Vec<Stmt>` 序列化成紧凑
    的二进制块，通过 `include_bytes!` 内嵌，消除启动时的词法/语法分析开销，
    并确保二进制中不需要明文脚本。
  - **阶段 3（可选的带类型 Rust 降级）**：把纯的、无副作用的函数以及紧凑的
    数值/字符串循环直接降级为 `src/lowered.rs` 中的 Rust `fn`，对动态特性
    （`%var%`、带运行期求值的闭包、动态 COM 派发）回退到
    `crates/ahk::Runtime`。
- **发布配置**：`opt-level = "z"`（或经 `--opt` 使用 `"s"` / `3`）、
  `lto = "thin"`、`codegen-units = 1`、`strip = true`、`panic = "abort"`。

### 4.3 模式 A 中不依赖 MSVC SDK 的 Windows 资源

为 Windows 构建时（在 Windows 上原生构建，或从 Linux 交叉编译），`build.rs`
**不**需要 `rc.exe` 或 `windres`：它使用 `crates/ahk-exe` 中的纯 Rust 资源
编译器（直接为 `RT_ICON`、`RT_GROUP_ICON`、`RT_VERSION`、`RT_MANIFEST` 与
`RT_RCDATA` 构建标准的 COFF `.res` / `.rsrc` 节），并通过
`cargo:rustc-link-arg` 把对象/资源交给 `rustc`。

---

## 5 模式 B：即时纯 Rust 打包与运行期语义

模式 B 在毫秒级编译脚本，不需要 `rustc` 或 `cargo`。

### 5.1 Windows PE `.rsrc` 打包（纯 Rust，跨平台）

`crates/ahk-exe` 不调用 Win32 的 `BeginUpdateResourceW` /
`UpdateResourceW`（它们只在 Windows 主机上可用），而是实现一个纯 Rust 的
PE32 / PE32+ 资源写入器，建立在
[`crates/ahk/src/h/pe_write.rs`](../../../crates/ahk/src/h/pe_write.rs) 引入的
同一个净室 PE 编码器之上：

1. 解析基础 runner `.exe` 的头部与现有的 `.rsrc` 树。
2. 合并/替换：
   - `RT_RCDATA` / `>AUTOHOTKEY SCRIPT<`（打包的主线脚本 + 方言头，与官方
     AutoHotkey 的资源名一致），
   - 每个 `FileInstall` 资源对应的 `RT_RCDATA` / `FILEINSTALL/<key>` 条目，
   - 来自 `;@Ahk2Exe-SetMainIcon` 或 `/icon` 的 `RT_ICON` +
     `RT_GROUP_ICON`，
   - 来自 `;@Ahk2Exe-Set*` 指令的 `RT_VERSION`（`VS_VERSIONINFO`），
   - 来自 `;@Ahk2Exe-UpdateManifest` 的 `RT_MANIFEST`，
   - 任何自定义的 `;@Ahk2Exe-AddResource` 条目。
3. 重新输出按 `FileAlignment` / `SectionAlignment` 对齐的 `.rsrc`，更新
   `SizeOfImage`、`DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE]` 与
   `OptionalHeader.Subsystem`（当设置了 `;@Ahk2Exe-ConsoleApp` 时），并
   重新计算可选的 PE 校验和。

由于这个写入器是纯 Rust 的（`no_std` + `alloc` 核心），**Linux 或 macOS
主机可以直接编译出有效的 Windows `.exe`**，从一个预构建的 Windows runner
存根出发，图标、清单与版本元数据都保持完好。

### 5.2 Unix ELF / Mach-O 的 Bundle v2 尾部

对于 Linux、macOS 与 FreeBSD 的可执行文件，模式 B 把当前的 `compile.rs`
v1 尾部演进为 **Bundle v2**：

```text
[ prebuilt runner binary ]
[ Bundle v2 payload:
    magic:        b"\n;ahk-compiled-bundle-v2\n"
    version:      u16 (2)
    flags:        u16 (bit 0 = deflate compressed, bit 1 = console)
    dialect:      length-prefixed UTF-8 ("v2" | "v1" | "v2.1" | "ks" | ...)
    script_name:  length-prefixed UTF-8
    script_bytes: length-prefixed UTF-8 (or deflate stream)
    file_installs: u32 count, each (key: String, bytes: Vec<u8>)
    resources:    u32 count, each (kind: u16/String, name: u16/String, lang: u16, bytes: Vec<u8>)
    crc32:        u32 (over payload body)
    footer_size:  u64 (byte length from magic to end of footer_size)
    footer_magic: b"AHK2EXE2"
]
```

读取最后 16 个字节（`footer_size` + `footer_magic`），编译出的 Unix 二进制
就能用 `O(1)` 次寻址定位它的包，而不用逐字节扫描整个可执行文件（同时保持
与 `compile.rs` 中 v1 尾部的向后兼容）。

### 5.3 主线编译产物的运行期语义（`A_IsCompiled`）

无论用模式 A 还是模式 B 构建，编译出的主线可执行文件都满足官方 AutoHotkey
的契约：

- **`A_IsCompiled`**：编译后为 `1`（未编译时 v1 为 `""`，v2 为 `0`）。
- **脚本身份变量**：
  - `A_ScriptFullPath` = `A_AhkPath` = 正在运行的编译产物的完整路径。
  - `A_ScriptName` = 编译产物的文件名。
  - `A_ScriptDir` = 包含编译产物的目录。
- **`FileInstall(Source, Dest [, Overwrite])`**：
  - 当 `A_IsCompiled` 为真时，在编译产物的 `FILE_INSTALLS` 表中查找
    `Source`（Windows 上做不区分大小写的路径规范化，所有平台上都做斜杠
    规范化），并把那些字节写入 `Dest`，遵循
    [`docs/file-family-v2.md`](../../file-family-v2.md) 中实测的确切
    `Overwrite` 规则。
  - 当 `A_IsCompiled` 为假时，照旧从磁盘复制 `Source`。
- **参数**：所有操作系统命令行参数都转发给 `A_Args`（v2）与 `%1%..%n%` /
  `%0%`（v1）。
- **`Reload` / `Edit`**：`Reload` 带着参数重新执行编译产物；`Edit` 会以明确
  的错误拒绝，因为编译产物没有可编辑的脚本文件。

---

## 6 共享 PE 基础设施与可选的 AHK_H 扩展

为主线 `ahk2exe` 设计的净室 PE 构建器与进程启动器有意保持模块化，使可选的
AHK_H 方言（`--dialect=h1` / `--dialect=h2`）可以复用它们，而不使主线构建
复杂化：

1. **最小 PE32+ 纯资源 DLL 构建器（`crates/ahk/src/h/pe_write.rs`）**：
   一个 `no_std`、仅用 `alloc` 的编码器，生成有效的 1024 字节 PE32+ DLL，
   其中包含 DOS 头、PE 签名、COFF 头（`IMAGE_FILE_DLL`）、PE32+ 可选头
   （`DataDirectory[2]` 指向 `.rsrc`）、`.rsrc` 节头，以及一个空的
   `IMAGE_RESOURCE_DIRECTORY`。
   - 立即支撑 AHK_H 的 `ResDllCreate(Path)`。
   - 构成底层的 PE 头/节输出器，模式 B 的完整 `.rsrc` 写入器在此基础上
     扩展出主线的 `RT_ICON`、`RT_VERSION`、`RT_MANIFEST` 与
     `>AUTOHOTKEY SCRIPT<`。
2. **进程启动原语（`Processes::launch_with_stdin` 与
   `Processes::run_binary`）**：
   - 支撑 AHK_H 的 `DynaRun`（以 stdin 上的脚本生成子 runner）与 `BinRun`
     （执行内存中的二进制映像）。
   - 也可被模式 A 的 `;@Ahk2Exe-PostExec` 与编译产物的自重载流程复用。
3. **可选的 AHK_H 打包开关**（仅在 `--dialect=h1|h2` 下生效）：
   - 内嵌 `LIB\*.AHK` 资源、`/Execute` 命令行模式，以及可选的受密码保护的
     脚本资源压缩。主线 v1 与 v2 的构建从不生成或加载 AHK_H 资源库。

---

## 7 实施路线图

| 阶段 | 交付物 | 范围 |
|---|---|---|
| **E0** | `docs/design/ahk2exe-design.md` + `crates/ahk/src/h/pe_write.rs`（净室的 `no_std` PE32+ `.rsrc` DLL 输出器）+ `ResDllCreate`、`BinRun`、`DynaRun` | 共享 PE 基础 + 关闭 H7 余下的待办行 |
| **E1** | `crates/ahk-exe` 前端：主线 `;@Ahk2Exe-*` 指令解析器、`#Include`/`Lib\` 打包器、静态 `FileInstall` 收集器、`A_IsCompiled` 运行期支持 | 主线 v2 / v1 |
| **E2** | 模式 B 纯 Rust 打包器：完整的 PE `.rsrc` 写入器（`>AUTOHOTKEY SCRIPT<`、`RT_ICON`、`RT_VERSION`、`RT_MANIFEST`、`ConsoleApp` 标志）+ Unix Bundle v2 尾部 | 主线 v2 / v1（零工具链快速路径） |
| **E3** | 模式 A Rust 直接 AOT 编译器：AST 能力分析器、Cargo 特性裁剪、生成的 Rust 入口点 + `include_bytes!` 内嵌、内置 `.res` 链接器 | 主线 v2 / v1（原生 Rust AOT） |
| **E4** | 序列化 AST 内嵌 + 可选的热路径 Rust 降级 + 跨目标 CI 矩阵（`windows-msvc`、`linux-gnu`、`apple-darwin`、`freebsd`） | 性能与分发 |
