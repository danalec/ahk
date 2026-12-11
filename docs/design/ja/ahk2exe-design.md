# Rust で直接コンパイルする mainline `ahk2exe`

| [English](../ahk2exe-design.md) | [Español](../es/ahk2exe-design.md) | [Português (Brasil)](../pt-BR/ahk2exe-design.md) | [Français](../fr/ahk2exe-design.md) | [Italiano](../it/ahk2exe-design.md) | [Polski](../pl/ahk2exe-design.md) | [Türkçe](../tr/ahk2exe-design.md) | [Deutsch](../de/ahk2exe-design.md) | [Русский](../ru/ahk2exe-design.md) | [日本語](ahk2exe-design.md) | [中文（简体）](../zh/ahk2exe-design.md) | [繁體中文](../zh-Hant/ahk2exe-design.md) | [한국어](../ko/ahk2exe-design.md) |

Language: 日本語


この文書は、**mainline AutoHotkey（v2.0.33 と v1.1.37.02）** のための、Rust ネイティブの `ahk2exe` コンパイラとパッケージャ（`crates/ahk-exe`、`ahk --compile` または単体の `ahk2exe` バイナリから呼び出されます）の設計を述べます。

主な目標は、レガシーの `Ahk2Exe.ahk` スクリプトと外部の `.bin` スタブのパイプラインを、単一の Rust ツールチェーンで置き換えることです。それは mainline AutoHotkey のスクリプトを、Windows、Linux、macOS、FreeBSD にわたる単体のネイティブ実行ファイルへ直接コンパイルし、**直接の Rust AOT コンパイル**（`rustc`/`cargo` でビルドされるツリーシェイクされたネイティブバイナリ）と **即時の純 Rust パッキング**（ゼロツールチェーンの単一ファイルバイナリ）の両方を支えます。

> **範囲の注記。** 1 から 5 の節のすべては **mainline AutoHotkey v2.0.33 と v1.1.37.02**（`--dialect=v2` と `--dialect=v1`、さらに `v2.1` と `ks`）を対象にします。任意の AHK_H パッキング拡張（`ResDllCreate`、`BinRun`、`DynaRun`、`LIB\*.AHK` の埋め込み）は [§6](#6-共有-pe-基盤と任意の-ahk_h-拡張) で簡単に扱い、同じ PE とプロセスのプリミティブを再利用しつつ mainline の方言に漏れないようにします。

---

## 1. 現在の状態と動機

ツリーはすでに [`crates/ahk-cli/src/compile.rs`](../../../crates/ahk-cli/src/compile.rs) に最小のパッケージャを出荷しています。`ahk --compile script.ahk` は `#Include` ディレクティブを解決し、実行中の `ahk` の実行ファイルをコピーし、トレーラ（`\n;ahk-compiled-script-v1\n` + 名前 + ソース）を追加します。起動時に `ahk` は自身を走査してトレーラを見つけ、埋め込まれたスクリプトを実行します。

そのプロトタイプは単体での配布を証明しますが、mainline `ahk2exe` の利用者が期待するものが欠けています:

1. **直接の Rust AOT コンパイルがない** — コンパイルされたバイナリはどれも、5 行のヘッドレスのユーティリティでも `ahk-cli` のランタイム全体（MCP サーバ、Window Spy、すべての方言、GUI/COM/FFI/サウンドのバックエンド）を運びます。
2. **`A_IsCompiled` / `FileInstall` の埋め込みがない** — `FileInstall` はコンパイルされたバイナリから同梱の資産を取り出せず、コンパイルされた実行ファイルはすべての引数を `A_Args` / `%1%..%n%` に転送するのではなく、ランナーの CLI フラグとして解釈します。
3. **`;@Ahk2Exe-*` コンパイラディレクティブがない** — アイコン（`SetMainIcon`）、バージョン情報（`SetVersion`、`SetDescription`、`SetCompanyName`、`SetCopyright`）、カスタムリソース（`AddResource`）、マニフェストのオプション（`UpdateManifest`）、サブシステムの切り替え（`ConsoleApp`）、条件付きコンパイルのブロック（`IgnoreBegin`/`IgnoreEnd`）は無視されます。
4. **ネイティブな Windows PE リソースの注入がない** — Windows エクスプローラのアイコン、バージョンのプロパティ、UAC のマニフェスト、`>AUTOHOTKEY SCRIPT<` は、追加されたファイルの末尾ではなく PE の `.rsrc` セクションにあります。

---

## 2. アーキテクチャの概要

`crates/ahk-exe` は **共有の mainline フロントエンド** と **2 つの交換可能なバックエンド**（モード A とモード B）に分かれます:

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

### モードの選択

| 基準 | モード A（`--mode=aot`、直接の Rust） | モード B（`--mode=pack`、純 Rust パック） |
|---|---|---|
| 必要なビルドツールチェーン | `rustc` + `cargo`（ターゲットの std/リンカ） | なし（`ahk` が動くところならどこでも動く） |
| ビルドの遅延 | 秒（キャッシュされたワークスペースの依存） | ミリ秒（50 ms 未満） |
| バイナリのサイズ | 最小（使われる機能のみ + LTO + strip） | 基本のランナースタブ + ペイロードのサイズ |
| 起動の遅延 | 最速（任意の事前コンパイルされた AST/IR、未使用の初期化はゼロ） | 速い（埋め込みペイロードを 1 度読む） |
| クロスコンパイル | インストールされた任意の Rust ターゲットトリプル | Windows の基本スタブがあれば Linux/macOS から Windows PE の `.exe` をクロスパックする |
| 向いているもの | 配布用バイナリ、小さな CLI、堅牢化したリリース | 即時のローカルビルド、Rust のない CI、速い反復 |

CLI は、明示的に求められたとき（または `ahk2exe` が AOT ツールチェーンの統合付きでビルドされたとき）は `--mode=aot` を既定とし、`--mode=pack` が渡されたとき、または Rust のツールチェーンがないときは、きれいに `--mode=pack` にフォールバックします。

---

## 3. mainline フロントエンド（`crates/ahk-exe`）

### 3.1 CLI インターフェース（mainline の `Ahk2Exe` と互換）

伝統的な `Ahk2Exe` のスイッチと現代の `ahk` のフラグの両方を受け付けます:

- `/in <script.ahk>`（または位置引数の `<script.ahk>`） — 入力のスクリプト。
- `/out <target.exe>`（または `-o <path>`） — 出力の実行ファイルのパス。
- `/icon <app.ico>`（または `--icon <path>`） — 実行ファイルのメインのアイコン。
- `/base <base.exe>`（または `/bin <base.bin>`） — モード B のパッキングのための基本スタブ。
- `/compress 0|1|2` — ペイロードの圧縮（モード B のバンドルの圧縮 / 任意の外部パッカのフック。`0` = なし、`1` = バンドル内の deflate/zlib）。
- `/silent [verbose]` — 対話のダイアログを抑止し、診断を stderr に出力します。
- `--dialect=v2|v1|v2.1|ks` — `#Requires` の自動検出を上書きします。
- `--mode=aot|pack` — 直接の Rust AOT コンパイルか、純 Rust のパッキングかを選びます。
- `--target=<triple>` — モード A のターゲットトリプル（またはモード B の一致するスタブの探索）。
- `--console` — コンソールのサブシステムを強制します（`;@Ahk2Exe-ConsoleApp` と同じ）。

### 3.2 `;@Ahk2Exe-*` ディレクティブのサポート

フロントエンドは最終的なバンドルの前にコメントを走査し、mainline AutoHotkey のコンパイラディレクティブを尊重します:

| ディレクティブ | `crates/ahk-exe` における mainline の意味 |
|---|---|
| `;@Ahk2Exe-IgnoreBegin` / `;@Ahk2Exe-IgnoreEnd` | コンパイル時に囲まれた行を取り除く（コンパイルされていない実行にのみ存在する）。 |
| `;@Ahk2Exe-Keep` | コンパイルされた出力にのみ、続く行のコメントを外す。 |
| `;@Ahk2Exe-SetMainIcon [file.ico]` | メインの `RT_GROUP_ICON` / `RT_ICON`（Windows）またはバンドルのメタデータ（Unix）を設定する。 |
| `;@Ahk2Exe-ConsoleApp` | Windows のサブシステムを `windows` から `console` に切り替える（モード A は `#![windows_subsystem]` を省き、モード B は `OptionalHeader.Subsystem` を `2` から `3` に反転する）。 |
| `;@Ahk2Exe-AddResource [*type] file [, name]` | 余分なリソースを `.rsrc`（Windows）とバンドルの表（クロスプラットフォーム）に埋め込む。 |
| `;@Ahk2Exe-SetName`, `SetDescription`, `SetVersion` / `SetFileVersion`, `SetProductVersion`, `SetCopyright`, `SetCompanyName`, `SetOrigFilename`, `SetInternalName`, `SetLegalTrademarks`, `SetProp` | Windows の `VS_VERSIONINFO`（`RT_VERSION`）リソースとコンパイル済みのメタデータを埋める。 |
| `;@Ahk2Exe-UpdateManifest [requireAdmin] [, name] [, version] [, uiAccess]` | `RT_MANIFEST`（PerMonitorV2 の DPI + コモンコントロール v6 + UAC の実行レベル）を生成またはパッチする。 |
| `;@Ahk2Exe-Bin` / `;@Ahk2Exe-Base` | 基本スタブ（モード B）またはターゲットアーキテクチャのヒント（モード A）を選ぶ。 |
| `;@Ahk2Exe-Let Name = Value` / `;@Ahk2Exe-Obey` | バージョン/パスのディレクティブのための、コンパイル時の変数置換（`%U_Name%`）。 |
| `;@Ahk2Exe-PostExec cmd` | 任意のビルド後のコマンド（信頼できないスクリプトではオプトイン / `--no-post-exec` で無効）。 |

### 3.3 `#Include`、標準の `Lib\`、静的な `FileInstall`

1. **インクルードとライブラリのバンドル**: [`crates/ahk-cli/src/includes.rs`](../../../crates/ahk-cli/src/includes.rs) を拡張し、`#Include`、`#IncludeAgain`、および 3 つの mainline AutoHotkey のライブラリフォルダ（`A_ScriptDir\Lib\`、`My Documents\AutoHotkey\Lib\`、`A_AhkDir\Lib\`）からの自動インクルードの関数を、公式の優先順でインライン化します。同時に、正確なランタイムのエラー行番号のために `#Include` の行マップを保ちます。
2. **静的な `FileInstall` の収集**: パースされた AST（`crates/ahk`）を歩き、すべての `FileInstall(Source, Dest [, Overwrite])` の呼び出し（v2）または `FileInstall, Source, Dest [, Overwrite]` のコマンド（v1）を探します。mainline AutoHotkey の規則に合わせます:
   - `Source` はコンパイル時の定数の文字列でなければなりません（`Source` の中の変数はコンパイル時のエラーとして診断され、公式の `Ahk2Exe` に合わせます）。
   - 一意な `Source` のパスはそれぞれ、宣言したスクリプトのディレクトリを基準に解決され、コンパイル時に 1 度読まれ、コンパイルされたバンドルにその正規のキーで保存されます。

---

## 4. モード A: 直接の Rust AOT コンパイル

モード A は mainline AutoHotkey のスクリプトを、直接ネイティブの Rust バイナリに変えます — `.bin` スタブのコピーもなく、未使用のサブシステムがリンクされることもありません。

### 4.1 AST に駆動される Cargo の機能ツリーシェイキング

Rust のエントリポイントを生成する前に、フロントエンドはパースされた `Vec<Stmt>` 上で速い静的パスを走らせ、`CapabilitySet` を計算します:

| `crates/ahk` / `crates/ahk-box` の機能フラグ | スクリプトが…を使うときに有効 |
|---|---|
| `dialect-v1` / `dialect-v2` / `dialect-v21` / `dialect-ks` | 検出された方言に一致（既定: 対象の単一方言だけがコンパイルに含まれる）。 |
| `gui` | `Gui`, `Menu`, `MsgBox`, `InputBox`, `FileSelect`, `DirSelect`, `ToolTip`, `TrayTip`, `Progress`, `SplashTextOn`. |
| `input` | `Send*`, `Click`, `Mouse*`, `HotKey`, `Hotstring`, `InputHook`, `GetKeyState`, ホットキー/ホットストリングのラベル。 |
| `windows` | `Win*`, `Control*`, `Monitor*`, `Pixel*`, `ImageSearch`. |
| `com` | `ComObject`, `ComObj*`, `ComValue`, `ComCall`. |
| `ffi` | `DllCall`, `CallbackCreate`, `NumGet`/`NumPut` の外部ポインタの呼び出し。 |
| `network` | `Download`. |
| `sound` | `SoundBeep`, `SoundPlay`, `SoundGet*`, `SoundSet*`. |
| `crypto-zip` | 圧縮またはハッシュの拡張（素の mainline スクリプトでは無効）。 |

スクリプトが動的呼び出しの構文（`%name%(...)` またはビルトイン上のリフレクション）を使う場合、アナライザは保守的に mainline の方言のサーフェス全体を有効にし、ランタイムの振る舞いが決して壊れないようにします。

### 4.2 生成される Rust クレートのレイアウト

モード A はユーザーのキャッシュフォルダの下に決定論的なビルドディレクトリを書きます（コンパイルをまたいで Cargo の増分アーティファクトのキャッシュを再利用し、同じ機能集合の再ビルドが数秒でリンクされるようにします）:

```text
<cache>/ahk2exe/<hash>/
├── Cargo.toml            # path dep on workspace crates/ahk + crates/ahk-box with tree-shaken features
├── build.rs              # (Windows target) embeds compiled .res (RT_ICON, RT_VERSION, RT_MANIFEST)
└── src/
    ├── main.rs           # minimal entrypoint: constructs CompiledBundle, starts Desktop, runs Runtime
    └── bundle.rs         # static SCRIPT, DIALECT, FILE_INSTALLS (include_bytes!), RESOURCES (include_bytes!)
```

生成される `main.rs` の主な性質:

- **サブシステムの制御**: `;@Ahk2Exe-ConsoleApp` または `--console` が有効でない限り、`#![cfg_attr(windows, windows_subsystem = "windows")]` を出力します。
- **ランナー CLI のオーバーヘッドがゼロ**: `--mcp`、`--spy`、`--surface`、`--compile`、`--check` を飛ばします。`argv[0]` の後の OS のコマンドライン引数はすべて `Runtime::with_args(...)`（`A_Args` / `%1%..%n%`）に直接入ります。
- **事前にパースされた、またはソースを埋め込んだスクリプト**:
  - **ステージ 1（即時）**: 前処理された UTF-8 のスクリプトのソースを `include_str!`（または圧縮したバイトを `include_bytes!`）で埋め込み、起動時に `ahk::parse_with` が 1 度パースします。
  - **ステージ 2（シリアライズされた AST）**: パースされた `Vec<Stmt>` をコンパイル時にコンパクトなバイナリの塊にシリアライズし、`include_bytes!` で埋め込み、起動時の字句解析/パースのコストをなくし、バイナリに平文のスクリプトを必要としないようにします。
  - **ステージ 3（任意の型付き Rust への降下）**: 純粋で副作用のない関数と、密な数値/文字列のループを `src/lowered.rs` の Rust の `fn` へ直接降下させ、動的な機能（`%var%`、ランタイム評価を伴うクロージャ、動的な COM のディスパッチ）では `crates/ahk::Runtime` にフォールバックします。
- **リリースプロファイル**: `opt-level = "z"`（または `--opt` で `"s"` / `3`）、`lto = "thin"`、`codegen-units = 1`、`strip = true`、`panic = "abort"`。

### 4.3 MSVC SDK に依存しないモード A の Windows リソース

Windows 向けにビルドするとき（Windows 上でネイティブに、または Linux からクロスコンパイルするとき）、`build.rs` は `rc.exe` も `windres` も **必要としません**。`crates/ahk-exe` の純 Rust のリソースコンパイラ（`RT_ICON`、`RT_GROUP_ICON`、`RT_VERSION`、`RT_MANIFEST`、`RT_RCDATA` のために標準の COFF の `.res` / `.rsrc` セクションを直接ビルドする）を使い、オブジェクト/リソースを `cargo:rustc-link-arg` で `rustc` に渡します。

---

## 5. モード B: 即時の純 Rust パッキングとランタイムの意味論

モード B は `rustc` も `cargo` も必要とせず、スクリプトをミリ秒でコンパイルします。

### 5.1 Windows PE の `.rsrc` パッキング（純 Rust、クロスプラットフォーム）

Win32 の `BeginUpdateResourceW` / `UpdateResourceW`（Windows のホストでしか動かない）を呼ぶ代わりに、`crates/ahk-exe` は [`crates/ahk/src/h/pe_write.rs`](../../../crates/ahk/src/h/pe_write.rs) で導入したのと同じクリーンルームの PE エンコーダの上に築いた、純 Rust の PE32 / PE32+ リソースライタを実装します:

1. 基本のランナーの `.exe` のヘッダと既存の `.rsrc` のツリーをパースする。
2. マージまたは置換する:
   - `RT_RCDATA` / `>AUTOHOTKEY SCRIPT<`（同梱の mainline のスクリプト + 方言のヘッダ。公式 AutoHotkey のリソース名に合わせる）、
   - 各 `FileInstall` の資産のための `RT_RCDATA` / `FILEINSTALL/<key>` の項目、
   - `;@Ahk2Exe-SetMainIcon` または `/icon` からの `RT_ICON` + `RT_GROUP_ICON`、
   - `;@Ahk2Exe-Set*` のディレクティブからの `RT_VERSION`（`VS_VERSIONINFO`）、
   - `;@Ahk2Exe-UpdateManifest` からの `RT_MANIFEST`、
   - 任意のカスタムの `;@Ahk2Exe-AddResource` の項目。
3. `FileAlignment` / `SectionAlignment` に合わせて `.rsrc` を再出力し、`SizeOfImage`、`DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE]`、`OptionalHeader.Subsystem`（`;@Ahk2Exe-ConsoleApp` が設定されているとき）を更新し、任意の PE チェックサムを再計算する。

このライタは純 Rust（`no_std` + `alloc` のコア）なので、**Linux や macOS のホストが有効な Windows の `.exe` をコンパイルできます**。ビルド済みの Windows のランナースタブから直接、アイコン、マニフェスト、バージョンのメタデータをそのままに。

### 5.2 Unix ELF / Mach-O の Bundle v2 トレーラ

Linux、macOS、FreeBSD の実行ファイルのために、モード B は現在の `compile.rs` の v1 トレーラを **Bundle v2** へ進化させます:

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

最後の 16 バイト（`footer_size` + `footer_magic`）を読むことで、コンパイルされた Unix のバイナリは実行ファイル全体をバイトごとに走査するのではなく、`O(1)` のシークでバンドルを見つけられます（`compile.rs` の v1 トレーラとの後方互換を保ちながら）。

### 5.3 mainline のコンパイル済みランタイムの意味論（`A_IsCompiled`）

モード A でビルドしてもモード B でビルドしても、コンパイルされた mainline の実行ファイルは公式の AutoHotkey のコントラクトを満たします:

- **`A_IsCompiled`**: コンパイルされているとき `1`（コンパイルされていないときは v1 で `""`、v2 で `0`）。
- **スクリプトの同一性の変数**:
  - `A_ScriptFullPath` = `A_AhkPath` = 実行中のコンパイル済みバイナリの完全なパス。
  - `A_ScriptName` = コンパイル済みバイナリのファイル名。
  - `A_ScriptDir` = コンパイル済みバイナリを含むディレクトリ。
- **`FileInstall(Source, Dest [, Overwrite])`**:
  - `A_IsCompiled` が真のとき、コンパイルされたバンドルの `FILE_INSTALLS` の表で `Source` を探し（Windows では大文字小文字を区別しないパスの正規化、どこでもスラッシュの正規化）、そのバイトを `Dest` に書きます。`Overwrite` の規則は [`docs/file-family-v2.md`](../../file-family-v2.md) で測ったとおりに従います。
  - `A_IsCompiled` が偽のとき、これまでどおりディスクから `Source` をコピーします。
- **引数**: OS のコマンドライン引数はすべて `A_Args`（v2）と `%1%..%n%` / `%0%`（v1）に転送されます。
- **`Reload` / `Edit`**: `Reload` はコンパイル済みバイナリをその引数で再実行します。`Edit` は明確なエラーで拒否します。コンパイル済みの実行ファイルには編集できるスクリプトのファイルがないからです。

---

## 6. 共有 PE 基盤と任意の AHK_H 拡張

mainline の `ahk2exe` のために設計したクリーンルームの PE ビルダとプロセスランチャは、意図的にモジュールのままにされ、任意の AHK_H の方言（`--dialect=h1` / `--dialect=h2`）が mainline のビルドを複雑にすることなくそれらを再利用できます:

1. **最小の PE32+ リソース専用 DLL ビルダ（`crates/ahk/src/h/pe_write.rs`）**: `no_std` で `alloc` だけを使うエンコーダで、有効な 1024 バイトの PE32+ DLL を出力します。それは DOS ヘッダ、PE シグネチャ、COFF ヘッダ（`IMAGE_FILE_DLL`）、PE32+ のオプションヘッダ（`.rsrc` を指す `DataDirectory[2]`）、`.rsrc` のセクションヘッダ、空の `IMAGE_RESOURCE_DIRECTORY` を含みます。
   - AHK_H の `ResDllCreate(Path)` をすぐに支えます。
   - モード B の完全な `.rsrc` ライタが mainline の `RT_ICON`、`RT_VERSION`、`RT_MANIFEST`、`>AUTOHOTKEY SCRIPT<` のために拡張する、低水準の PE ヘッダ/セクションの出力部になります。
2. **プロセスの起動のプリミティブ（`Processes::launch_with_stdin` と `Processes::run_binary`）**:
   - AHK_H の `DynaRun`（標準入力のスクリプトで子のランナーを起動する）と `BinRun`（メモリ内のバイナリイメージを実行する）を支えます。
   - モード A の `;@Ahk2Exe-PostExec` と、コンパイル済みの自己再読み込みの流れでも再利用できます。
3. **任意の AHK_H のパッキングのスイッチ**（`--dialect=h1|h2` でのみ有効）:
   - `LIB\*.AHK` のリソースの埋め込み、`/Execute` のコマンドラインモード、任意のパスワードで保護したスクリプトのリソースの圧縮。mainline の v1 と v2 のビルドは AHK_H のリソースライブラリを決して出力もロードもしません。

---

## 7. 実装のロードマップ

| フェーズ | 成果物 | 範囲 |
|---|---|---|
| **E0** | `docs/design/ahk2exe-design.md` + `crates/ahk/src/h/pe_write.rs`（クリーンルームの `no_std` PE32+ `.rsrc` DLL エミッタ）+ `ResDllCreate`、`BinRun`、`DynaRun` | 共有 PE 基盤 + 残っている H7 の保留行を閉じる |
| **E1** | `crates/ahk-exe` のフロントエンド: mainline の `;@Ahk2Exe-*` ディレクティブのパーサ、`#Include`/`Lib\` のバンドラ、静的な `FileInstall` のコレクタ、`A_IsCompiled` のランタイムサポート | mainline の v2 / v1 |
| **E2** | モード B の純 Rust パッカ: 完全な PE の `.rsrc` ライタ（`>AUTOHOTKEY SCRIPT<`、`RT_ICON`、`RT_VERSION`、`RT_MANIFEST`、`ConsoleApp` のフラグ）+ Unix Bundle v2 のトレーラ | mainline の v2 / v1（ゼロツールチェーンの高速経路） |
| **E3** | モード A の直接の Rust AOT コンパイラ: AST の機能アナライザ、Cargo の機能ツリーシェイキング、生成された Rust のエントリポイント + `include_bytes!` の埋め込み、組み込みの `.res` リンカ | mainline の v2 / v1（ネイティブの Rust AOT） |
| **E4** | シリアライズされた AST の埋め込み + 任意のホットパスの Rust への降下 + クロスターゲットの CI マトリクス（`windows-msvc`、`linux-gnu`、`apple-darwin`、`freebsd`） | 性能と配布 |
