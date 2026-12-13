# Mainline `ahk2exe` Compiled Directly in Rust

| [English](ahk2exe-design.md) | [Español](es/ahk2exe-design.md) | [Português (Brasil)](pt-BR/ahk2exe-design.md) | [Français](fr/ahk2exe-design.md) | [Italiano](it/ahk2exe-design.md) | [Polski](pl/ahk2exe-design.md) | [Türkçe](tr/ahk2exe-design.md) | [Deutsch](de/ahk2exe-design.md) | [Русский](ru/ahk2exe-design.md) | [日本語](ja/ahk2exe-design.md) | [中文（简体）](zh/ahk2exe-design.md) | [繁體中文](zh-Hant/ahk2exe-design.md) | [한국어](ko/ahk2exe-design.md) |

Language: English


This document specifies the design of a Rust-native `ahk2exe` compiler and
packager (`crates/ahk-exe`, invoked through `ahk --compile` or a standalone
`ahk2exe` binary) for **mainline AutoHotkey (v2.0.33 and v1.1.37.02)**.

The primary goal is to replace the legacy `Ahk2Exe.ahk` script and external
`.bin` stub pipeline with a single Rust toolchain that compiles mainline
AutoHotkey scripts directly into standalone native executables across Windows,
Linux, macOS, and FreeBSD — supporting both **direct Rust AOT compilation**
(tree-shaken native binaries built with `rustc`/`cargo`) and **instant
pure-Rust packing** (zero-toolchain single-file binaries).

> **Scope note.** Everything in sections 1 through 5 targets **mainline
> AutoHotkey v2.0.33 and v1.1.37.02** (`--dialect=v2` and `--dialect=v1`, plus
> `v2.1` and `ks`). Optional AHK_H packaging extensions (`ResDllCreate`,
> `BinRun`, `DynaRun`, `LIB\*.AHK` embedding) are covered briefly in
> [§6](#6-shared-pe-infrastructure-and-optional-ahk_h-extensions) so they reuse
> the same PE and process primitives without leaking into the mainline dialects.

---

## 1. Current state and motivation

The tree already ships a minimal packager in
[`crates/ahk-cli/src/compile.rs`](../../crates/ahk-cli/src/compile.rs):
`ahk --compile script.ahk` resolves `#Include` directives, copies the running
`ahk` executable, and appends a trailer (`\n;ahk-compiled-script-v1\n` + name +
source). At startup, `ahk` scans itself for the trailer and executes the
embedded script.

That prototype proves standalone delivery, but lacks what mainline `ahk2exe`
users expect:

1. **No direct Rust AOT compilation** — every compiled binary carries the entire
   `ahk-cli` runtime (MCP server, Window Spy, all dialects, GUI/COM/FFI/sound
   backends) even for a five-line headless utility.
2. **No `A_IsCompiled` / `FileInstall` embedding** — `FileInstall` cannot
   extract bundled assets from the compiled binary, and compiled executables
   still parse runner CLI flags instead of forwarding every argument to
   `A_Args` / `%1%..%n%`.
3. **No `;@Ahk2Exe-*` compiler directives** — icons (`SetMainIcon`), version
   info (`SetVersion`, `SetDescription`, `SetCompanyName`, `SetCopyright`),
   custom resources (`AddResource`), manifest options (`UpdateManifest`),
   subsystem switching (`ConsoleApp`), and conditional compilation blocks
   (`IgnoreBegin`/`IgnoreEnd`) are ignored.
4. **No native Windows PE resource injection** — Windows Explorer icons,
   version properties, UAC manifests, and `>AUTOHOTKEY SCRIPT<` live in the PE
   `.rsrc` section, not in an appended file tail.

---

## 2. Architecture overview

`crates/ahk-exe` is split into a **shared mainline frontend** and **two
interchangeable backends** (Mode A and Mode B):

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

### Choosing the mode

| Criterion | Mode A (`--mode=aot`, direct Rust) | Mode B (`--mode=pack`, pure-Rust pack) |
|---|---|---|
| Build toolchain needed | `rustc` + `cargo` (target std/linker) | None (works anywhere `ahk` runs) |
| Build latency | Seconds (cached workspace deps) | Milliseconds (< 50 ms) |
| Binary size | Minimal (only used features + LTO + strip) | Size of base runner stub + payload |
| Startup latency | Fastest (optional pre-compiled AST/IR, zero unused init) | Fast (reads embedded payload once) |
| Cross-compilation | Any installed Rust target triple | Cross-packs Windows PE `.exe` from Linux/macOS given a Windows base stub |
| Best for | Distribution binaries, small CLIs, hardened releases | Instant local builds, CI without Rust, rapid iteration |

The CLI defaults to `--mode=aot` when explicitly requested (or when `ahk2exe`
is built with AOT toolchain integration) and falls back cleanly to
`--mode=pack` when `--mode=pack` is passed or no Rust toolchain is present.

---

## 3. Mainline frontend (`crates/ahk-exe`)

### 3.1 CLI interface (compatible with mainline `Ahk2Exe`)

Both traditional `Ahk2Exe` switches and modern `ahk` flags are accepted:

- `/in <script.ahk>` (or positional `<script.ahk>`) — input script.
- `/out <target.exe>` (or `-o <path>`) — output executable path.
- `/icon <app.ico>` (or `--icon <path>`) — main executable icon.
- `/base <base.exe>` (or `/bin <base.bin>`) — base stub for Mode B packing.
- `/compress 0|1|2` — payload compression (Mode B bundle compression / optional
  external packer hook; `0` = none, `1` = deflate/zlib inside bundle).
- `/silent [verbose]` — suppress interactive dialogs and print diagnostics to
  stderr.
- `--dialect=v2|v1|v2.1|ks` — override `#Requires` auto-detection.
- `--mode=aot|pack` — select direct Rust AOT compilation vs. pure-Rust packing.
- `--target=<triple>` — target triple for Mode A (or matching stub lookup for
  Mode B).
- `--console` — force console subsystem (equivalent to `;@Ahk2Exe-ConsoleApp`).

### 3.2 `;@Ahk2Exe-*` directive support

The frontend scans comments before final bundling, honoring mainline AutoHotkey
compiler directives:

| Directive | Mainline semantics in `crates/ahk-exe` |
|---|---|
| `;@Ahk2Exe-IgnoreBegin` / `;@Ahk2Exe-IgnoreEnd` | Strip enclosed lines when compiling (present only in uncompiled runs). |
| `;@Ahk2Exe-Keep` | Uncomment the following line(s) only in compiled output. |
| `;@Ahk2Exe-SetMainIcon [file.ico]` | Set the main `RT_GROUP_ICON` / `RT_ICON` (Windows) or bundle metadata (Unix). |
| `;@Ahk2Exe-ConsoleApp` | Switch Windows subsystem from `windows` to `console` (Mode A `#![windows_subsystem]` omitted; Mode B flips `OptionalHeader.Subsystem` from `2` to `3`). |
| `;@Ahk2Exe-AddResource [*type] file [, name]` | Embed an extra resource into `.rsrc` (Windows) and the bundle table (cross-platform). |
| `;@Ahk2Exe-SetName`, `SetDescription`, `SetVersion` / `SetFileVersion`, `SetProductVersion`, `SetCopyright`, `SetCompanyName`, `SetOrigFilename`, `SetInternalName`, `SetLegalTrademarks`, `SetProp` | Populate the Windows `VS_VERSIONINFO` (`RT_VERSION`) resource and compiled metadata. |
| `;@Ahk2Exe-UpdateManifest [requireAdmin] [, name] [, version] [, uiAccess]` | Generate or patch `RT_MANIFEST` (PerMonitorV2 DPI + Common Controls v6 + UAC execution level). |
| `;@Ahk2Exe-Bin` / `;@Ahk2Exe-Base` | Select base stub (Mode B) or target architecture hint (Mode A). |
| `;@Ahk2Exe-Let Name = Value` / `;@Ahk2Exe-Obey` | Compile-time variable substitution (`%U_Name%`) for version/path directives. |
| `;@Ahk2Exe-PostExec cmd` | Optional post-build command (opt-in / disabled under `--no-post-exec` for untrusted scripts). |

### 3.3 `#Include`, standard `Lib\`, and static `FileInstall`

1. **Include & library bundling**: extends
   [`crates/ahk-cli/src/includes.rs`](../../crates/ahk-cli/src/includes.rs) to
   inline `#Include`, `#IncludeAgain`, and auto-included functions from the
   three mainline AutoHotkey library folders (`A_ScriptDir\Lib\`,
   `My Documents\AutoHotkey\Lib\`, and `A_AhkDir\Lib\`) in official precedence
   order, while preserving `#Include` line maps for accurate runtime error line
   numbers.
2. **Static `FileInstall` collection**: walks the parsed AST (`crates/ahk`) for
   every `FileInstall(Source, Dest [, Overwrite])` call (v2) or
   `FileInstall, Source, Dest [, Overwrite]` command (v1). Matching mainline
   AutoHotkey rules:
   - `Source` must be a compile-time constant string (variables in `Source` are
     diagnosed as a compile-time error, matching official `Ahk2Exe`).
   - Each unique `Source` path is resolved relative to the declaring script's
     directory, read once at compile time, and stored under its canonical key
     in the compiled bundle.

---

## 4. Mode A: Direct Rust AOT compilation

Mode A turns a mainline AutoHotkey script into a native Rust binary directly —
no `.bin` stub copying and no unused subsystems linked in.

### 4.1 AST-driven Cargo feature tree-shaking

Before generating the Rust entrypoint, the frontend runs a fast static pass
over the parsed `Vec<Stmt>` to compute a `CapabilitySet`:

| Feature flag in `crates/ahk` / `crates/ahk-box` | Enabled when the script uses… |
|---|---|
| `dialect-v1` / `dialect-v2` / `dialect-v21` / `dialect-ks` | Matching detected dialect (default: only the single target dialect is compiled in). |
| `gui` | `Gui`, `Menu`, `MsgBox`, `InputBox`, `FileSelect`, `DirSelect`, `ToolTip`, `TrayTip`, `Progress`, `SplashTextOn`. |
| `input` | `Send*`, `Click`, `Mouse*`, `HotKey`, `Hotstring`, `InputHook`, `GetKeyState`, hotkey/hotstring labels. |
| `windows` | `Win*`, `Control*`, `Monitor*`, `Pixel*`, `ImageSearch`. |
| `com` | `ComObject`, `ComObj*`, `ComValue`, `ComCall`. |
| `ffi` | `DllCall`, `CallbackCreate`, `NumGet`/`NumPut` external pointer calls. |
| `network` | `Download`. |
| `sound` | `SoundBeep`, `SoundPlay`, `SoundGet*`, `SoundSet*`. |
| `crypto-zip` | Compression or hashing extensions (disabled for plain mainline scripts). |

If the script uses dynamic call syntax (`%name%(...)` or reflection over
builtins), the analyzer conservatively enables the full mainline dialect
surface so runtime behavior never breaks.

### 4.2 Generated Rust crate layout

Mode A writes a deterministic build directory under the user's cache folder
(reusing Cargo's incremental artifact cache across compilations so rebuilds of
the same feature set link in a few seconds):

```text
<cache>/ahk2exe/<hash>/
├── Cargo.toml            # path dep on workspace crates/ahk + crates/ahk-box with tree-shaken features
├── build.rs              # (Windows target) embeds compiled .res (RT_ICON, RT_VERSION, RT_MANIFEST)
└── src/
    ├── main.rs           # minimal entrypoint: constructs CompiledBundle, starts Desktop, runs Runtime
    └── bundle.rs         # static SCRIPT, DIALECT, FILE_INSTALLS (include_bytes!), RESOURCES (include_bytes!)
```

Key properties of the generated `main.rs`:

- **Subsystem control**: emits `#![cfg_attr(windows, windows_subsystem = "windows")]`
  unless `;@Ahk2Exe-ConsoleApp` or `--console` is active.
- **Zero runner CLI overhead**: skips `--mcp`, `--spy`, `--surface`,
  `--compile`, and `--check`; every OS command-line argument after `argv[0]`
  goes straight into `Runtime::with_args(...)` (`A_Args` / `%1%..%n%`).
- **Pre-parsed or source-embedded script**:
  - **Stage 1 (immediate)**: embeds the preprocessed UTF-8 script source via
    `include_str!` (or compressed bytes via `include_bytes!`), parsed once by
    `ahk::parse_with` at startup.
  - **Stage 2 (serialized AST)**: serializes the parsed `Vec<Stmt>` at compile
    time into a compact binary blob embedded via `include_bytes!`, eliminating
    lexing/parsing cost at launch and ensuring no plaintext script is required
    in the binary.
  - **Stage 3 (optional typed Rust lowering)**: lowers pure, side-effect-free
    functions and tight numeric/string loops directly to Rust `fn`s in
    `src/lowered.rs`, falling back to `crates/ahk::Runtime` for dynamic
    features (`%var%`, closures with runtime eval, dynamic COM dispatch).
- **Release profile**: `opt-level = "z"` (or `"s"` / `3` via `--opt`),
  `lto = "thin"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

### 4.3 Windows resources in Mode A without MSVC SDK dependency

When building for Windows (natively on Windows or cross-compiling from Linux),
`build.rs` does **not** require `rc.exe` or `windres`: it uses the pure-Rust
resource compiler in `crates/ahk-exe` (building standard COFF `.res` / `.rsrc`
sections directly for `RT_ICON`, `RT_GROUP_ICON`, `RT_VERSION`, `RT_MANIFEST`,
and `RT_RCDATA`) and passes the object/resource to `rustc` via
`cargo:rustc-link-arg`.

---

## 5. Mode B: Instant pure-Rust packing and runtime semantics

Mode B compiles a script in milliseconds without requiring `rustc` or `cargo`.

### 5.1 Windows PE `.rsrc` packing (pure Rust, cross-platform)

Instead of calling Win32 `BeginUpdateResourceW` / `UpdateResourceW` (which only
works on Windows hosts), `crates/ahk-exe` implements a pure-Rust PE32 / PE32+
resource writer built on the same clean-room PE encoder introduced in
[`crates/ahk/src/h/pe_write.rs`](../../crates/ahk/src/h/pe_write.rs):

1. Parses the base runner `.exe` headers and existing `.rsrc` tree.
2. Merges/replaces:
   - `RT_RCDATA` / `>AUTOHOTKEY SCRIPT<` (the bundled mainline script +
     dialect header, matching official AutoHotkey's resource name),
   - `RT_RCDATA` / `FILEINSTALL/<key>` entries for each `FileInstall` asset,
   - `RT_ICON` + `RT_GROUP_ICON` from `;@Ahk2Exe-SetMainIcon` or `/icon`,
   - `RT_VERSION` (`VS_VERSIONINFO`) from `;@Ahk2Exe-Set*` directives,
   - `RT_MANIFEST` from `;@Ahk2Exe-UpdateManifest`,
   - Any custom `;@Ahk2Exe-AddResource` entries.
3. Re-emits `.rsrc` aligned to `FileAlignment` / `SectionAlignment`, updates
   `SizeOfImage`, `DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE]`, and
   `OptionalHeader.Subsystem` (when `;@Ahk2Exe-ConsoleApp` is set), and
   recomputes the optional PE checksum.

Because this writer is pure Rust (`no_std` + `alloc` core), **a Linux or macOS
host can compile a valid Windows `.exe`** directly from a prebuilt Windows
runner stub with icons, manifests, and version metadata intact.

### 5.2 Unix ELF / Mach-O Bundle v2 trailer

For Linux, macOS, and FreeBSD executables, Mode B evolves the current
`compile.rs` v1 trailer into **Bundle v2**:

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

Reading the last 16 bytes (`footer_size` + `footer_magic`) lets a compiled Unix
binary locate its bundle in `O(1)` seeks instead of scanning the entire
executable byte-by-byte (while preserving backwards compatibility with the v1
trailer in `compile.rs`).

### 5.3 Mainline compiled runtime semantics (`A_IsCompiled`)

Whether built with Mode A or Mode B, a compiled mainline executable satisfies
the official AutoHotkey contract:

- **`A_IsCompiled`**: `1` when compiled (`""` in v1 and `0` in v2 when
  uncompiled).
- **Script identity variables**:
  - `A_ScriptFullPath` = `A_AhkPath` = full path of the running compiled binary.
  - `A_ScriptName` = filename of the compiled binary.
  - `A_ScriptDir` = directory containing the compiled binary.
- **`FileInstall(Source, Dest [, Overwrite])`**:
  - When `A_IsCompiled` is true, looks up `Source` in the compiled bundle's
    `FILE_INSTALLS` table (case-insensitive path normalization on Windows,
    slash-normalized everywhere) and writes those bytes to `Dest`, honoring the
    exact `Overwrite` rules measured in
    [`docs/file-family-v2.md`](../file-family-v2.md).
  - When `A_IsCompiled` is false, copies `Source` from disk as before.
- **Arguments**: all OS command-line arguments are forwarded to `A_Args` (v2)
  and `%1%..%n%` / `%0%` (v1).
- **`Reload` / `Edit`**: `Reload` re-executes the compiled binary with its
  arguments; `Edit` refuses with a clear error because a compiled executable
  has no editable script file.

---

## 6. Shared PE infrastructure and optional AHK_H extensions

The clean-room PE builder and process launchers designed for mainline `ahk2exe`
are intentionally kept modular so the optional AHK_H dialect (`--dialect=h1` /
`--dialect=h2`) can reuse them without complicating mainline builds:

1. **Minimal PE32+ resource-only DLL builder (`crates/ahk/src/h/pe_write.rs`)**:
   a `no_std`, `alloc`-only encoder that emits a valid 1024-byte PE32+ DLL
   containing a DOS header, PE signature, COFF header (`IMAGE_FILE_DLL`),
   PE32+ optional header (`DataDirectory[2]` pointing to `.rsrc`), a `.rsrc`
   section header, and an empty `IMAGE_RESOURCE_DIRECTORY`.
   - Powers AHK_H `ResDllCreate(Path)` immediately.
   - Forms the low-level PE header/section emitter that Mode B's full `.rsrc`
     writer extends for mainline `RT_ICON`, `RT_VERSION`, `RT_MANIFEST`, and
     `>AUTOHOTKEY SCRIPT<`.
2. **Process launch primitives (`Processes::launch_with_stdin` and
   `Processes::run_binary`)**:
   - Power AHK_H `DynaRun` (spawning a child runner with a script on stdin) and
     `BinRun` (executing an in-memory binary image).
   - Also reusable by Mode A's `;@Ahk2Exe-PostExec` and compiled self-reload
     flows.
3. **Optional AHK_H packaging switches** (only active under `--dialect=h1|h2`):
   - Embedding `LIB\*.AHK` resources, `/Execute` command-line mode, and
     optional password-protected compression of the script resource. Mainline
     v1 and v2 builds never emit or load AHK_H resource libraries.

---

## 7. Implementation roadmap

| Phase | Deliverable | Scope |
|---|---|---|
| **E0** | `docs/design/ahk2exe-design.md` + `crates/ahk/src/h/pe_write.rs` (clean-room `no_std` PE32+ `.rsrc` DLL emitter) + `ResDllCreate`, `BinRun`, `DynaRun` | Shared PE foundation + closes remaining H7 pending rows |
| **E1** | `crates/ahk-exe` frontend: mainline `;@Ahk2Exe-*` directive parser, `#Include`/`Lib\` bundler, static `FileInstall` collector, `A_IsCompiled` runtime support | Mainline v2 / v1 |
| **E2** | Mode B pure-Rust packer: full PE `.rsrc` writer (`>AUTOHOTKEY SCRIPT<`, `RT_ICON`, `RT_VERSION`, `RT_MANIFEST`, `ConsoleApp` flag) + Unix Bundle v2 trailer | Mainline v2 / v1 (zero-toolchain fast path) |
| **E3** | Mode A direct Rust AOT compiler: AST capability analyzer, Cargo feature tree-shaking, generated Rust entrypoint + `include_bytes!` embedding, built-in `.res` linker | Mainline v2 / v1 (native Rust AOT) |
| **E4** | Serialized AST embedding + optional hot-path Rust lowering + cross-target CI matrix (`windows-msvc`, `linux-gnu`, `apple-darwin`, `freebsd`) | Performance & distribution |
