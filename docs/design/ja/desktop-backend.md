# デスクトップバックエンド

| [English](../desktop-backend.md) | [Español](../es/desktop-backend.md) | [Português (Brasil)](../pt-BR/desktop-backend.md) | [Français](../fr/desktop-backend.md) | [Italiano](../it/desktop-backend.md) | [Polski](../pl/desktop-backend.md) | [Türkçe](../tr/desktop-backend.md) | [Deutsch](../de/desktop-backend.md) | [Русский](../ru/desktop-backend.md) | [日本語](desktop-backend.md) | [中文（简体）](../zh/desktop-backend.md) | [繁體中文](../zh-Hant/desktop-backend.md) | [한국어](../ko/desktop-backend.md) |

Language: 日本語


言語自身は I/O を行いません。スクリプトがマシンに対して行うすべて — キーを打つ、ポインタを動かす、ピクセルを読む、ウィンドウを見る、クリップボードを読む、ライブラリを呼ぶ — は 1 つのトレイトを通り、それを実装するクレートが `ahk-box` です。この文書はその実装についてのものです。

短く言えば、そして最初に読むべきこと: **バックエンドは Linux のデスクトップです。** そのキーボードは uinput デバイス、ポインタは uinput デバイス、画面は `grim` で読み、ダイアログは `zenity`、サウンドは `pactl` です。Linux でないホストでもクレートはコンパイルでき、それらの動作のどれもが理由で答えます — プリミティブがカーネルのデバイスなら `NotLinux`、そうでなければプリミティブが呼び出すプログラムの失敗（`grim failed: sh: line 0: grim: not found`）です。誤った値で答えることはなく、`false` で答えることもありません。その拒否は正直で、知っておく価値がありますが、それはボックスの答えであって、別のホストのスクリプトの答えではありません。Windows、macOS、FreeBSD には、それぞれのマシンに答えるネイティブのバックエンドがあります（[platforms.md](../../platforms.md)）。

ファイル、ネットワーク（`curl`）、ネイティブ呼び出し（ホスト自身のライブラリ）は、デスクトップのものではなくプログラムのものです。他のホストではネイティブのバックエンドが残りにも答えます。

ボックスはさらに、**GUI とメニュー**（ウィンドウの GTK ヘルパー経由）、**セッションのオブジェクトモデル**（D-Bus。そのオブジェクトは `DBusObject` で、Windows にしか存在しない `ProgID` のためのボックスのゲストを含む）、**X11 のメッセージングとイベント**、**プロセスのメモリの読み取り**（`/proc/self/mem`）を運びます。これらはこの文書の最後で述べます。

## 深掘りの章

- [機能、入力、ウィンドウ、ホットキー、GUI](../../backend/capabilities.md) — キーボード、ポインタ、画面、ウィンドウ、クリップボード、サウンド、ダイアログ、ファイル、ネットワーク、デバイスのプロセス、ホットキー、X11 のメッセージング/イベント、GTK の GUI/メニュー
- [ネイティブ呼び出し、変数、COM/D-Bus、Wayland/XKB、メモリ](../../backend/native-and-ipc.md) — `DllCall`、Win32 ライブラリのマッピング、マシンと環境の変数、ネイティブの COM シムと `DBusObject`、ユニバーサルな XKB/Wayland/AT-SPI2、`/proc/self/mem`
- [windows-backend.md](../../windows-backend.md) と [desktop-backend-windows.md](desktop-backend-windows.md) — ネイティブ Windows バックエンドの詳細
- [platforms.md](../../platforms.md) — Linux、Windows、macOS、FreeBSD にわたるプラットフォームマトリクス

## 17 の機能

`ahk::desktop::Desktop` は 17 のトレイトの和で、独自のメソッドを持ちません。デスクトップは自分が持つものを書き、書かないメソッドは既定にフォールバックします。既定のほとんどは「このデスクトップは…できません」のような文で拒否し、いくつかは何も言わないマシンの空の値で答えます。

| トレイト | 何のためか | ボックスが実装するか |
| --- | --- | --- |
| `Keyboard` | テキストを入力する、キーを押す、キーを押したままにする、どのキーが下がっているかを読む。 | はい、uinput で。 |
| `Pointer` | クリックする、移動する、ボタンを押したままにして離す、位置を読む、速度と遅延を設定する。 | はい、絶対座標の uinput ポインタで。 |
| `Screen` | 領域をキャプチャする、ピクセルを読む、色を探す、画面のサイズを読む。 | はい、`grim` で。 |
| `WindowsRead` | ウィンドウがアクティブか、存在するか、アクティブなもののタイトル。 | はい、コンポジタ経由で。 |
| `WindowsChange` | ウィンドウの変更: 移動する、タイトルを書く、アクティブにする、閉じる。 | はい、コンポジタ経由で。 |
| `Processes` | コマンドを実行する、プログラムを起動する、環境変数を読み書きする。 | はい、`sh -c` 経由で。 |
| `Files` | ファイル、フォルダ、ini のすべての操作、および作業ディレクトリ。 | はい、ファイルシステム上で。 |
| `Clipboard` | クリップボードのテキストを読む、書く。 | はい、`wl-paste` / `wl-copy` または `xclip` / `xsel` で。 |
| `Timers` | デスクトップがタイマーを引き受けるか。 | はい — そして引き受けません。 |
| `Hotkeys` | ホットキーを登録する、取り除く、一覧する、どれが発火したかを尋ねる。 | はい、キーボードを監視して。 |
| `Native` | ライブラリの関数を呼ぶ。 | はい、トランポリンで。 |
| `Com` | セッションのオブジェクトモデル: 別のプログラムのオブジェクトと、そのメンバー。 | はい、D-Bus で、v1 の COM のシムで、そして Windows の `ProgID` のためのゲストで。 |
| `Sound` | 音量を読み設定する、ミュートを読み設定する、ファイルを再生する、音を鳴らす。 | はい、`pactl` と `paplay` で。 |
| `Machine` | ユーザー、コンピュータ、シェル、フォルダ、バージョン、言語、昇格、アイドル時間。 | はい、Linux のマシンから。 |
| `Dialogs` | 入力ボックス、ファイルの選択、フォルダの選択。 | はい、`zenity` で。 |
| `Network` | ファイルをダウンロードする。 | はい、`curl` で。 |
| `Pictures` | 画像を読み込む、画面で画像を探す。 | はい、`png` クレートと `grim` で。 |

ウィンドウは 1 つではなく 2 つのトレイトです。`WindowsRead` はマシンに尋ね、`WindowsChange` はマシンに書きます。問いを発する名前と書き込みを行う名前は同じマシンの能力を必要とせず、一方を持つホストが他方を持たなければならないわけでもありません。トレイト `Windows` は 2 つの和で、独自のメソッドを持ちません。`Desktop` が運ぶ名前であり、呼び出し側が知る名前です。

分割の背後の設計判断はトレイト自体にあります。キーボードがありポインタのないデスクトップは、ポインタについてだけそう言い、ポインタを求めるスクリプトはなぜ得られないかを告げられます。ブランケット実装はないので、新しい実装者は 17 のすべてを書き、コンパイラがどれも忘れられていないことを確かめます。

そこから従う規則: **マシンが答えられない問いは、理由とともに失敗します。** `false` で答えることも、ゼロで答えることもありません。正しいウィンドウが手前にあるか分からないスクリプトは止まらなければなりません。間違ったウィンドウに入力するスクリプトは、失敗するスクリプトより悪いからです。

## プラットフォームを並べて

方言の名前はどのプラットフォームでも同じです。違うのはデスクトップだけであり、それは大きく違います。

| 領域 | Linux + Wayland（ボックス） | Linux + X11 | FreeBSD | macOS | Windows（このワークステーション） |
| --- | --- | --- | --- | --- | --- |
| キーボード | uinput デバイス、現れるまで 4 秒 | Xlib 経由の XTEST、または uinput | Xlib 経由の XTEST | CoreGraphics のイベント、アクセシビリティ付き | user32 の `SendInput`、`WH_JOURNALPLAYBACK`（`SendPlay`）、`BlockInput` |
| ポインタ | 絶対座標の uinput デバイス | XTEST、サーバのフォーカスを尊重する | XTEST、サーバのフォーカスを尊重する | CoreGraphics のイベント、アクセシビリティ付き | user32 の `SendInput` |
| 画面 | `grim` | Xlib 経由の `XGetImage` | Xlib 経由の `XGetImage` | `screencapture`、サイズとモニタは CoreGraphics から | `BitBlt` と `GetDIBits` |
| ウィンドウの読み取り | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` | Xlib のトップレベル | Xlib のトップレベル | 列挙と pid は `CGWindowListCopyWindowInfo`、テキストとコントロールはアクセシビリティの子 | `EnumWindows` と user32 の条件 |
| スクリプトのウィンドウ | ウィンドウの GTK ヘルパー | ウィンドウの GTK ヘルパー | ウィンドウの GTK ヘルパー | Mac のヘルパー（`helper/ahk-gui-mac.py`）、ボックスのヘルパーと同じ JSON 行 | user32 のウィンドウ |
| 別のプログラムのウィンドウの変更 | コンポジタの IPC、それがなければ理由 | Xlib のトップレベル一覧と EWMH | Xlib のトップレベル一覧と EWMH | アクセシビリティ: `AXPosition`、`AXSize`、`AXTitle`、`AXRaise`、および閉じるボタンとズームのボタン | `EnumWindows` と user32 の条件 |
| クリップボード | `wl-paste` / `wl-copy` | `xclip` または `xsel`、または理由 | `xclip` または `xsel` | `pbpaste` / `pbcopy` | user32 のクリップボード |
| サウンド | `pactl` / `paplay` | 同じコマンド | マスターとマイクの音量/ミュートにはネイティブの基本 `/usr/sbin/mixer`、再生には `paplay`/`pw-play`/`play`/`aplay` | CoreAudio、AppleScript のミキサー、`afplay` | WASAPI のエンドポイント音量 |
| ダイアログ | `zenity` | `zenity` | FreeBSD ports の `zenity` / `notify-send` | ピッカーは `osascript`、メッセージのボックスはウィンドウのヘルパーがスクリプトのアイコン付きで描く | シェルの `IFileDialog` |
| ファイル | ファイルシステム | ファイルシステム | ファイルシステム | ファイルシステム — 動く | ファイルシステム — 動く |
| ネットワーク | `curl` | `curl` | `curl` | `curl` — 動く | `curl` — 動く |
| ホットキー | 監視する `/dev/input/eventN`（ホットキー、ホットストリング、`EVIOCGRAB` + `/dev/uinput` による選択的な `InputHook`） | サーバの X11 のキー + `/dev/input/eventN` の選択的な `InputHook` | `XGrabKey` + XInput2（`libXi.so.6` の `XI_RawKey*`/`XI_RawButton*`）のホットストリングとフックのキーバインド、および `XGrabKeyboard` の選択的な `InputHook` | Carbon の `RegisterEventHotKey` + `CGEventTap` のホットストリングと `InputHook` | `RegisterHotKey` + `WH_KEYBOARD_LL`/`WH_MOUSE_LL` の `InputHook` とホットストリング |
| ネイティブ呼び出し | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` — 動く、マシンのトランポリン付き | `LoadLibraryW` / `GetProcAddress` — 動く |
| Windows のライブラリ | raven | raven | 拒否: Windows のローダがない | 拒否: Windows のローダがない | 直接呼ばれる。raven はない |
| マシン | Linux のマシン | Linux のマシン | 環境 | Unix のマシン | 環境 |
| 画像 | `png` + `grim` | `png` + `XGetImage` | `png` | `png` | ファイルは `png`、画面はキャプチャ |
| プロセスのメモリ | `/proc/self/mem` | `/proc/self/mem` | `/proc/self/mem`（procfs がマウントされている場合） | `mach_vm_read_overwrite` と `mach_vm_write` | `ReadProcessMemory` |
| オブジェクトモデル | シム、D-Bus、ゲスト | シム、D-Bus、ゲスト | シムと D-Bus | アプリケーションの AppleScript | COM |

バックエンドは同じ 17 のトレイトの 3 つの実装です:

- `LabDesktop` は `ahk-box::desktop` とその兄弟モジュールにあり、uinput/Wayland のものです。ランナーが既定で作るもので、どこでもコンパイルでき、Linux で動きます。
- `X11Desktop` は `ahk-box::x11` にあり、X11 のものです。Linux と FreeBSD にコンパイルゲートされ、Xlib と XTEST のシンボルが解決されるとき `AHK_DESKTOP=x11` で選ばれます。追加的で、選ばれても `desktop.rs` の何も振る舞いを変えません。
- `WindowsDesktop` は `ahk-box::windows` にあり、Windows のものです。Windows にコンパイルゲートされ、ランナーはターゲットだけでそこではそれを作ります（`crates/ahk-cli/src/main.rs:154-171`）。それを選ぶスイッチはありません。代わりに選ぶべき Linux のデスクトップがそこにないからです。その計画は [`windows-backend.md`](../../windows-backend.md) にあります。

Mac のデスクトップは、macOS の枝を持つボックスの `LabDesktop` です。クリップボード、画面、ダイアログ、サウンドの再生、ファイルを開くことはシステムのツールを通り、キーボード、ポインタ、モニタはマシンの CoreGraphics です（`ahk-box::macos::desktop`）。人がイベントの投稿を許していないプロセスは、アクセシビリティ権限の名前で拒否し、それが保持していたキーは実行の終わりに放されます。セッションのウィンドウと外部ウィンドウのコントロールは `ahk-box::macos::windows` と `ahk-box::macos::accessibility` から、ホットキー（Carbon の `RegisterEventHotKey`）、ホットストリング（`CGEventTap` + `CGEventKeyboardGetUnicodeString`）、ライブな `InputHook`（`CGEventTap`）は `ahk-box::macos::hotkeys` から、サウンドは `ahk-box::macos::sound` から、アプリケーションの自動化は `ahk-box::macos::applescript` から、プロセスのメモリは `mach_vm_read_overwrite`/`mach_vm_write` から、スクリプトの GUI とポップアップメニューは PyObjC ヘルパー（`helper/ahk-gui-mac.py`）から来ます。人がイベントの投稿や画面の読み取りを許していないプロセスは権限の名前で拒否し、それが保持していたキー、ボタン、ホットキーは実行の終わりに解放されます。外部ウィンドウのメッセージング、フォルダの保存/名前ピッカー、AppleScript のオブジェクトインターフェース、macOS の GUI ヘルパーのすべての操作（`64/64`、拒否 0）は、今や運ばれています。マシンの理由でまだ拒否するのは、外部ウィンドウの常に手前/アルファ/領域です（Mac のアクセシビリティにはその種の属性がありません）。

FreeBSD のデスクトップは `ahk-box::x11` の `X11Desktop` で、そこでは既定です（`ahk-box::freebsd`）。FreeBSD には uinput デバイスがなく、ランナーはキーボードが拒否するデスクトップでは起動しません。2 つのデスクトップは別々です。共有する唯一のコードは `ahk-box::bsd` で、2 つのマシンが本当に共通に持つデータ層のわずかなプリミティブ（`ps` から取るプロセスの表、`sockaddr` の BSD のレイアウト、`O_NONBLOCK` の番号）です。そのモジュールが共有のすべてで、各デスクトップはそこから取るものを名指しするので、1 つのファイルを削除すれば 2 つを再び分離できます。

名前はどのプラットフォームでも v2 の名前です。このツリーのデスクトップは Linux のもので、Windows のものはスクリプトのマシンが動くマシンの問いに答えます。

FreeBSD はクレートが名指しするもう 1 つのホストです。`/dev/uinput` がないので、X11 バックエンドそのものです。

### 「失敗する」とは正確には何か

ホストが持たない機能は `false` で答えることも、ゼロで答えることもありません。文を伴う `Err` で答え、ランタイムがそれをレポートの `error` にします。スクリプトは `try` で捕まえられ、クライアントは `error` から読み出せます。

どのホストでも失敗ではないものは、答えが本当に「いいえ」である問いです。そこにないウィンドウは `Absent` で `WinExist` は 0 と答え、そこにないファイルは空のテキストです。「いいえ」と「分からない」の違いが `WindowAnswer` enum の要点すべてで、Wayland セッションでのフォーカス確認がウィンドウタイトルではなくピクセルである理由です。

## 実際のデスクトップを動かす

このランタイムのスクリプトは、人がすることをします:

- フォーカスを持つものにキーを打ちます。
- 実際のポインタを動かし、実際のものをクリックします。
- プログラムを起動でき、スクリプトが終わっても起動したままです。
- クリップボードに書け、クリップボードはすべてと共有されます。
- マシンの音量を設定できます。
- ユーザーに問いを発し、答えを待てます。

3 つの習慣がそれを安全にします。

**実行する前にスクリプトを読んでください。** サンドボックスも許可のプロンプトもありません。ターミナルに入力される `Send "rm -rf"` は、人がそれを入力しているのと同じです。どこかから来たスクリプトは、まず読むべきスクリプトです。

**緊急停止を覚えておいてください。** 実行は pid ファイルを通じて外から止められ、pid ファイルは [ランナーとレポート](../../runner-and-report.md#the-pid-file-and-the-emergency-stop) で述べています。`--timeout` フラグとステップのレールはランタイム内部の境界で、どちらもすでに遅い文を止めません。

**フォーカスを確認し、仮定しないでください。** 間違ったウィンドウに入力するスクリプトは、失敗するスクリプトより悪いです。デスクトップが何であっても動く 3 つの読み取りは `MouseGetPos`、`PixelGetColor`、`PixelSearch` で、コンポジタが描くフレームから読みます。`WinActive` と `WinExist` はウィンドウ水準の問いで、フォーカスを公開しないコンポジタでは、答えは推測ではなく理由です。

キーボードとポインタの最初の使用はそれぞれ 4 秒かかります。コンポジタがデバイスを採用しなければならないからです。1 回クリックして 1 ピクセルを読むスクリプトは 9 秒かかるスクリプトで、それは回帰ではありません。デバイスが本物のデバイスであることの代価です。

---
