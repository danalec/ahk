# 以 Rust 直接編譯的主線 `ahk2exe`

| [English](../ahk2exe-design.md) | [Español](../es/ahk2exe-design.md) | [Português (Brasil)](../pt-BR/ahk2exe-design.md) | [Français](../fr/ahk2exe-design.md) | [Italiano](../it/ahk2exe-design.md) | [Polski](../pl/ahk2exe-design.md) | [Türkçe](../tr/ahk2exe-design.md) | [Deutsch](../de/ahk2exe-design.md) | [Русский](../ru/ahk2exe-design.md) | [日本語](../ja/ahk2exe-design.md) | [中文（简体）](../zh/ahk2exe-design.md) | [繁體中文](ahk2exe-design.md) | [한국어](../ko/ahk2exe-design.md) |

Language: 繁體中文


本文規定一個 Rust 原生的 `ahk2exe` 編譯器與打包器（`crates/ahk-exe`，
透過 `ahk --compile` 或獨立的 `ahk2exe` 二進位檔呼叫）的設計，對象是
**主線 AutoHotkey（v2.0.33 與 v1.1.37.02）**。

主要目標是以單一的 Rust 工具鏈，取代舊有的 `Ahk2Exe.ahk` 腳本與外部
`.bin` stub 管線；該工具鏈把主線 AutoHotkey 腳本直接編譯成獨立的原生
執行檔，橫跨 Windows、Linux、macOS 與 FreeBSD — 同時支援**直接的 Rust
AOT 編譯**（以 `rustc`/`cargo` 建置、經功能剪裁的原生二進位檔）與**即時的
純 Rust 打包**（零工具鏈的單一檔案二進位檔）。

> **範圍說明。** 第 1 節到第 5 節的一切都以**主線 AutoHotkey v2.0.33 與
> v1.1.37.02**（`--dialect=v2` 與 `--dialect=v1`，加上 `v2.1` 與 `ks`）為
> 對象。選用的 AHK_H 打包擴充（`ResDllCreate`、`BinRun`、`DynaRun`、
> `LIB\*.AHK` 內嵌）在[§6](#6-共用-pe-基礎設施與選用的-ahk_h-擴充)簡要
> 涵蓋，以便它們重用相同的 PE 與行程基本操作，而不滲入主線方言。

---

## 1 目前的狀態與動機

這棵樹已經在 [`crates/ahk-cli/src/compile.rs`](../../../crates/ahk-cli/src/compile.rs)
提供一個最小的打包器：`ahk --compile script.ahk` 會解析 `#Include` 指令、
複製正在執行的 `ahk` 執行檔，並附加一段尾部
（`\n;ahk-compiled-script-v1\n` + 名稱 + 原始碼）。啟動時，`ahk` 會掃描
自己以尋找該尾部，並執行內嵌的腳本。

那個原型證明了獨立交付可行，但缺少主線 `ahk2exe` 使用者所期待的：

1. **沒有直接的 Rust AOT 編譯** — 每個編譯後的二進位檔都帶著整個
   `ahk-cli` 執行期（MCP 伺服器、Window Spy、所有方言、GUI/COM/FFI/音效
   後端），即使只是五行的無頭小工具。
2. **沒有 `A_IsCompiled` / `FileInstall` 內嵌** — `FileInstall` 無法從
   編譯後的二進位檔取出隨附的資產，而編譯後的執行檔仍會解析執行器的命令列
   旗標，而不是把每個引數轉給 `A_Args` / `%1%..%n%`。
3. **沒有 `;@Ahk2Exe-*` 編譯器指令** — 圖示（`SetMainIcon`）、版本資訊
   （`SetVersion`、`SetDescription`、`SetCompanyName`、`SetCopyright`）、
   自訂資源（`AddResource`）、manifest 選項（`UpdateManifest`）、子系統
   切換（`ConsoleApp`），以及條件編譯區塊（`IgnoreBegin`/`IgnoreEnd`）都被
   忽略。
4. **沒有原生的 Windows PE 資源注入** — Windows 檔案總管的圖示、版本屬性、
   UAC manifest 與 `>AUTOHOTKEY SCRIPT<` 都住在 PE 的 `.rsrc` 區段，而不是
   附加的檔案尾部。

---

## 2 架構總覽

`crates/ahk-exe` 分成一個**共用的主線前端**與**兩個可互換的後端**（模式 A
與模式 B）：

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

### 如何選擇模式

| 準則 | 模式 A（`--mode=aot`，直接 Rust） | 模式 B（`--mode=pack`，純 Rust 打包） |
|---|---|---|
| 所需的建置工具鏈 | `rustc` + `cargo`（目標的 std/連結器） | 無（在 `ahk` 能執行的任何地方都可用） |
| 建置延遲 | 數秒（快取的工作區相依項） | 數毫秒（< 50 ms） |
| 二進位檔大小 | 最小（只有用到的功能 + LTO + strip） | 基礎執行器 stub + 載荷的大小 |
| 啟動延遲 | 最快（可選的預先編譯 AST/IR，零無用初始化） | 快（讀取內嵌載荷一次） |
| 交叉編譯 | 任何已安裝的 Rust 目標三元組 | 在給定 Windows 基礎 stub 下，從 Linux/macOS 交叉打包 Windows PE `.exe` |
| 最適合 | 散佈用的二進位檔、小型 CLI、強化過的發行 | 即時的本機建置、沒有 Rust 的 CI、快速迭代 |

當明確要求時（或 `ahk2exe` 以 AOT 工具鏈整合建置時），CLI 預設為
`--mode=aot`；而當傳入 `--mode=pack` 或沒有 Rust 工具鏈時，則乾淨地退回
`--mode=pack`。

---

## 3 主線前端（`crates/ahk-exe`）

### 3.1 命令列介面（相容於主線 `Ahk2Exe`）

傳統的 `Ahk2Exe` 參數與現代的 `ahk` 旗標都接受：

- `/in <script.ahk>`（或位置參數 `<script.ahk>`）— 輸入腳本。
- `/out <target.exe>`（或 `-o <path>`）— 輸出執行檔路徑。
- `/icon <app.ico>`（或 `--icon <path>`）— 主執行檔圖示。
- `/base <base.exe>`（或 `/bin <base.bin>`）— 模式 B 打包用的基礎 stub。
- `/compress 0|1|2` — 載荷壓縮（模式 B 的 bundle 壓縮／可選的外部打包器
  掛鉤；`0` = 不壓縮，`1` = bundle 內使用 deflate/zlib）。
- `/silent [verbose]` — 抑制互動式對話框，並把診斷印到 stderr。
- `--dialect=v2|v1|v2.1|ks` — 覆寫 `#Requires` 的自動偵測。
- `--mode=aot|pack` — 選擇直接的 Rust AOT 編譯或純 Rust 打包。
- `--target=<triple>` — 模式 A 的目標三元組（或模式 B 的對應 stub 查找）。
- `--console` — 強制使用主控台子系統（等同於 `;@Ahk2Exe-ConsoleApp`）。

### 3.2 `;@Ahk2Exe-*` 指令支援

前端在最終打包之前掃描註解，遵循主線 AutoHotkey 的編譯器指令：

| 指令 | 在 `crates/ahk-exe` 中的主線語意 |
|---|---|
| `;@Ahk2Exe-IgnoreBegin` / `;@Ahk2Exe-IgnoreEnd` | 編譯時移除其間的列（僅存在於未編譯的執行中）。 |
| `;@Ahk2Exe-Keep` | 只在編譯後的輸出中，把接下來的一列（或多列）取消註解。 |
| `;@Ahk2Exe-SetMainIcon [file.ico]` | 設定主要的 `RT_GROUP_ICON` / `RT_ICON`（Windows）或 bundle 的中繼資料（Unix）。 |
| `;@Ahk2Exe-ConsoleApp` | 把 Windows 子系統從 `windows` 切換為 `console`（模式 A 省略 `#![windows_subsystem]`；模式 B 把 `OptionalHeader.Subsystem` 從 `2` 翻成 `3`）。 |
| `;@Ahk2Exe-AddResource [*type] file [, name]` | 把額外的資源內嵌到 `.rsrc`（Windows）與 bundle 表（跨平台）。 |
| `;@Ahk2Exe-SetName`, `SetDescription`, `SetVersion` / `SetFileVersion`, `SetProductVersion`, `SetCopyright`, `SetCompanyName`, `SetOrigFilename`, `SetInternalName`, `SetLegalTrademarks`, `SetProp` | 填入 Windows 的 `VS_VERSIONINFO`（`RT_VERSION`）資源與編譯後的中繼資料。 |
| `;@Ahk2Exe-UpdateManifest [requireAdmin] [, name] [, version] [, uiAccess]` | 產生或修補 `RT_MANIFEST`（PerMonitorV2 DPI + Common Controls v6 + UAC 執行層級）。 |
| `;@Ahk2Exe-Bin` / `;@Ahk2Exe-Base` | 選擇基礎 stub（模式 B）或目標架構提示（模式 A）。 |
| `;@Ahk2Exe-Let Name = Value` / `;@Ahk2Exe-Obey` | 編譯期的變數替換（`%U_Name%`），用於版本/路徑指令。 |
| `;@Ahk2Exe-PostExec cmd` | 可選的建置後命令（需主動啟用／在 `--no-post-exec` 下對不受信任的腳本停用）。 |

### 3.3 `#Include`、標準 `Lib\` 與靜態 `FileInstall`

1. **Include 與程式庫打包**：擴充
   [`crates/ahk-cli/src/includes.rs`](../../../crates/ahk-cli/src/includes.rs)，
   依官方優先順序把 `#Include`、`#IncludeAgain`，以及三個主線 AutoHotkey
   程式庫資料夾（`A_ScriptDir\Lib\`、`My Documents\AutoHotkey\Lib\` 與
   `A_AhkDir\Lib\`）中自動包含的函式內聯進來，同時保留 `#Include` 的行
   對應，以取得準確的執行期錯誤行號。
2. **靜態 `FileInstall` 收集**：走訪解析後的 AST（`crates/ahk`），找出每個
   `FileInstall(Source, Dest [, Overwrite])` 呼叫（v2）或
   `FileInstall, Source, Dest [, Overwrite]` 命令（v1）。遵循主線
   AutoHotkey 的規則：
   - `Source` 必須是編譯期常數字串（`Source` 中的變數會被診斷為編譯期
     錯誤，與官方 `Ahk2Exe` 一致）。
   - 每個唯一的 `Source` 路徑都相對於宣告它的腳本目錄解析，在編譯期讀取
     一次，並以其標準鍵存入編譯後的 bundle。

---

## 4 模式 A：直接 Rust AOT 編譯

模式 A 直接把主線 AutoHotkey 腳本變成原生的 Rust 二進位檔 — 不複製
`.bin` stub，也不連結未使用的子系統。

### 4.1 由 AST 驅動的 Cargo 功能剪裁

在產生 Rust 進入點之前，前端對解析後的 `Vec<Stmt>` 執行一趟快速的靜態
分析，計算出 `CapabilitySet`：

| `crates/ahk` / `crates/ahk-box` 中的功能旗標 | 當腳本使用……時啟用 |
|---|---|
| `dialect-v1` / `dialect-v2` / `dialect-v21` / `dialect-ks` | 相符的已偵測方言（預設：只編入單一目標方言）。 |
| `gui` | `Gui`、`Menu`、`MsgBox`、`InputBox`、`FileSelect`、`DirSelect`、`ToolTip`、`TrayTip`、`Progress`、`SplashTextOn`。 |
| `input` | `Send*`、`Click`、`Mouse*`、`HotKey`、`Hotstring`、`InputHook`、`GetKeyState`、熱鍵/熱字串標籤。 |
| `windows` | `Win*`、`Control*`、`Monitor*`、`Pixel*`、`ImageSearch`。 |
| `com` | `ComObject`、`ComObj*`、`ComValue`、`ComCall`。 |
| `ffi` | `DllCall`、`CallbackCreate`、`NumGet`/`NumPut` 的外部指標呼叫。 |
| `network` | `Download`。 |
| `sound` | `SoundBeep`、`SoundPlay`、`SoundGet*`、`SoundSet*`。 |
| `crypto-zip` | 壓縮或雜湊擴充（對單純的主線腳本停用）。 |

如果腳本使用動態呼叫語法（`%name%(...)` 或對內建函式的反射），分析器會
保守地啟用完整的主線方言介面，使執行期行為永不中斷。

### 4.2 產生的 Rust crate 佈局

模式 A 在使用者的快取資料夾下寫出一個確定性的建置目錄（跨編譯重用 Cargo
的增量產物快取，使同一組功能的重建在數秒內完成連結）：

```text
<cache>/ahk2exe/<hash>/
├── Cargo.toml            # path dep on workspace crates/ahk + crates/ahk-box with tree-shaken features
├── build.rs              # (Windows target) embeds compiled .res (RT_ICON, RT_VERSION, RT_MANIFEST)
└── src/
    ├── main.rs           # minimal entrypoint: constructs CompiledBundle, starts Desktop, runs Runtime
    └── bundle.rs         # static SCRIPT, DIALECT, FILE_INSTALLS (include_bytes!), RESOURCES (include_bytes!)
```

產生的 `main.rs` 的主要性質：

- **子系統控制**：除非 `;@Ahk2Exe-ConsoleApp` 或 `--console` 生效，否則會
  產生 `#![cfg_attr(windows, windows_subsystem = "windows")]`。
- **零執行器 CLI 負擔**：略過 `--mcp`、`--spy`、`--surface`、`--compile`
  與 `--check`；`argv[0]` 之後的每個作業系統命令列引數都直接進入
  `Runtime::with_args(...)`（`A_Args` / `%1%..%n%`）。
- **預先解析或內嵌原始碼的腳本**：
  - **階段 1（立即）**：透過 `include_str!` 內嵌前處理過的 UTF-8 腳本
    原始碼（或透過 `include_bytes!` 內嵌壓縮後的位元組），啟動時由
    `ahk::parse_with` 解析一次。
  - **階段 2（序列化的 AST）**：在編譯期把解析後的 `Vec<Stmt>` 序列化成
    精簡的二進位 blob，透過 `include_bytes!` 內嵌，消除啟動時的詞法分析/
    解析成本，並確保二進位檔中不需要明文腳本。
  - **階段 3（可選的型別化 Rust 降轉）**：把純粹、無副作用的函式與緊湊的
    數值/字串迴圈直接降轉為 `src/lowered.rs` 中的 Rust `fn`，動態功能
    （`%var%`、帶執行期求值的閉包、動態 COM 分派）則退回
    `crates/ahk::Runtime`。
- **發行設定檔**：`opt-level = "z"`（或經 `--opt` 指定 `"s"` / `3`）、
  `lto = "thin"`、`codegen-units = 1`、`strip = true`、`panic = "abort"`。

### 4.3 模式 A 中不依賴 MSVC SDK 的 Windows 資源

為 Windows 建置時（在 Windows 上原生建置，或從 Linux 交叉編譯），
`build.rs` **不**需要 `rc.exe` 或 `windres`：它使用 `crates/ahk-exe` 中的
純 Rust 資源編譯器（直接為 `RT_ICON`、`RT_GROUP_ICON`、`RT_VERSION`、
`RT_MANIFEST` 與 `RT_RCDATA` 建構標準的 COFF `.res` / `.rsrc` 區段），並
透過 `cargo:rustc-link-arg` 把物件/資源交給 `rustc`。

---

## 5 模式 B：即時的純 Rust 打包與執行期語意

模式 B 在數毫秒內編譯腳本，不需要 `rustc` 或 `cargo`。

### 5.1 Windows PE `.rsrc` 打包（純 Rust、跨平台）

`crates/ahk-exe` 不呼叫 Win32 的 `BeginUpdateResourceW` /
`UpdateResourceW`（那只在 Windows 主機上有效），而是實作一個純 Rust 的
PE32 / PE32+ 資源寫入器，建構在
[`crates/ahk/src/h/pe_write.rs`](../../../crates/ahk/src/h/pe_write.rs) 所
引入的同一個淨室 PE 編碼器之上：

1. 解析基礎執行器 `.exe` 的標頭與現有的 `.rsrc` 樹。
2. 合併/取代：
   - `RT_RCDATA` / `>AUTOHOTKEY SCRIPT<`（隨附的主線腳本 + 方言標頭，
     與官方 AutoHotkey 的資源名稱一致），
   - 每個 `FileInstall` 資產的 `RT_RCDATA` / `FILEINSTALL/<key>` 項目，
   - 來自 `;@Ahk2Exe-SetMainIcon` 或 `/icon` 的 `RT_ICON` +
     `RT_GROUP_ICON`，
   - 來自 `;@Ahk2Exe-Set*` 指令的 `RT_VERSION`（`VS_VERSIONINFO`），
   - 來自 `;@Ahk2Exe-UpdateManifest` 的 `RT_MANIFEST`，
   - 任何自訂的 `;@Ahk2Exe-AddResource` 項目。
3. 重新輸出對齊到 `FileAlignment` / `SectionAlignment` 的 `.rsrc`，更新
   `SizeOfImage`、`DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE]` 與
   `OptionalHeader.Subsystem`（當設定了 `;@Ahk2Exe-ConsoleApp` 時），並
   重算選用的 PE 校驗和。

因為這個寫入器是純 Rust（`no_std` + `alloc` 核心），**Linux 或 macOS 主機
可以直接編譯出有效的 Windows `.exe`**，從預先建置的 Windows 執行器 stub
出發，圖示、manifest 與版本中繼資料都完好。

### 5.2 Unix ELF / Mach-O 的 Bundle v2 尾部

對 Linux、macOS 與 FreeBSD 的執行檔，模式 B 把目前 `compile.rs` 的 v1 尾部
演化為 **Bundle v2**：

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

讀取最後 16 個位元組（`footer_size` + `footer_magic`），讓編譯後的 Unix
二進位檔以 `O(1)` 次尋覓定位它的 bundle，而不必逐位元組掃描整個執行檔
（同時保留與 `compile.rs` 中 v1 尾部的向下相容）。

### 5.3 主線編譯後的執行期語意（`A_IsCompiled`）

無論以模式 A 或模式 B 建置，編譯後的主線執行檔都滿足官方 AutoHotkey 的
契約：

- **`A_IsCompiled`**：編譯後為 `1`（未編譯時 v1 是 `""`、v2 是 `0`）。
- **腳本身分變數**：
  - `A_ScriptFullPath` = `A_AhkPath` = 執行中編譯後二進位檔的完整路徑。
  - `A_ScriptName` = 編譯後二進位檔的檔名。
  - `A_ScriptDir` = 包含編譯後二進位檔的目錄。
- **`FileInstall(Source, Dest [, Overwrite])`**：
  - 當 `A_IsCompiled` 為真時，在編譯後 bundle 的 `FILE_INSTALLS` 表中
    查找 `Source`（Windows 上做不分大小寫的路徑正規化，各處都做斜線
    正規化），並把那些位元組寫到 `Dest`，遵循在
    [`docs/file-family-v2.md`](../../file-family-v2.md) 中量測到的確切
    `Overwrite` 規則。
  - 當 `A_IsCompiled` 為假時，照舊從磁碟複製 `Source`。
- **引數**：所有作業系統命令列引數都轉給 `A_Args`（v2）與
  `%1%..%n%` / `%0%`（v1）。
- **`Reload` / `Edit`**：`Reload` 帶著它的引數重新執行編譯後的二進位檔；
  `Edit` 以清楚的錯誤拒絕，因為編譯後的執行檔沒有可編輯的腳本檔案。

---

## 6 共用 PE 基礎設施與選用的 AHK_H 擴充

為主子線 `ahk2exe` 設計的淨室 PE 建置器與行程啟動器刻意保持模組化，使選用
的 AHK_H 方言（`--dialect=h1` / `--dialect=h2`）可以重用它們，而不使主線
建置複雜化：

1. **最小的 PE32+ 純資源 DLL 建置器（`crates/ahk/src/h/pe_write.rs`）**：
   一個 `no_std`、僅用 `alloc` 的編碼器，輸出有效的 1024 位元組 PE32+
   DLL，包含 DOS 標頭、PE 簽章、COFF 標頭（`IMAGE_FILE_DLL`）、PE32+
   選用標頭（`DataDirectory[2]` 指向 `.rsrc`）、`.rsrc` 區段標頭，以及
   空的 `IMAGE_RESOURCE_DIRECTORY`。
   - 立即支撐 AHK_H 的 `ResDllCreate(Path)`。
   - 構成低階的 PE 標頭/區段輸出器，模式 B 的完整 `.rsrc` 寫入器在其上
     擴充主線的 `RT_ICON`、`RT_VERSION`、`RT_MANIFEST` 與
     `>AUTOHOTKEY SCRIPT<`。
2. **行程啟動基本操作（`Processes::launch_with_stdin` 與
   `Processes::run_binary`）**：
   - 支撐 AHK_H 的 `DynaRun`（以 stdin 上的腳本啟動子執行器）與
     `BinRun`（執行記憶體中的二進位映像）。
   - 也可供模式 A 的 `;@Ahk2Exe-PostExec` 與編譯後的自我重載流程重用。
3. **選用的 AHK_H 打包開關**（僅在 `--dialect=h1|h2` 下生效）：
   - 內嵌 `LIB\*.AHK` 資源、`/Execute` 命令列模式，以及選用的密碼保護
     腳本資源壓縮。主線 v1 與 v2 的建置從不輸出或載入 AHK_H 資源程式庫。

---

## 7 實作路線圖

| 階段 | 交付項目 | 範圍 |
|---|---|---|
| **E0** | `docs/design/ahk2exe-design.md` + `crates/ahk/src/h/pe_write.rs`（淨室的 `no_std` PE32+ `.rsrc` DLL 輸出器）+ `ResDllCreate`、`BinRun`、`DynaRun` | 共用的 PE 基礎 + 關閉其餘 H7 待辦列 |
| **E1** | `crates/ahk-exe` 前端：主線 `;@Ahk2Exe-*` 指令解析器、`#Include`/`Lib\` 打包器、靜態 `FileInstall` 收集器、`A_IsCompiled` 執行期支援 | 主線 v2 / v1 |
| **E2** | 模式 B 純 Rust 打包器：完整的 PE `.rsrc` 寫入器（`>AUTOHOTKEY SCRIPT<`、`RT_ICON`、`RT_VERSION`、`RT_MANIFEST`、`ConsoleApp` 旗標）+ Unix Bundle v2 尾部 | 主線 v2 / v1（零工具鏈快速路徑） |
| **E3** | 模式 A 直接 Rust AOT 編譯器：AST 能力分析器、Cargo 功能剪裁、產生的 Rust 進入點 + `include_bytes!` 內嵌、內建的 `.res` 連結器 | 主線 v2 / v1（原生 Rust AOT） |
| **E4** | 序列化的 AST 內嵌 + 可選的熱路徑 Rust 降轉 + 跨目標 CI 矩陣（`windows-msvc`、`linux-gnu`、`apple-darwin`、`freebsd`） | 效能與散佈 |
