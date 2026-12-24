# 桌面後端

| [English](../desktop-backend.md) | [Español](../es/desktop-backend.md) | [Português (Brasil)](../pt-BR/desktop-backend.md) | [Français](../fr/desktop-backend.md) | [Italiano](../it/desktop-backend.md) | [Polski](../pl/desktop-backend.md) | [Türkçe](../tr/desktop-backend.md) | [Deutsch](../de/desktop-backend.md) | [Русский](../ru/desktop-backend.md) | [日本語](../ja/desktop-backend.md) | [中文（简体）](../zh/desktop-backend.md) | [繁體中文](desktop-backend.md) | [한국어](../ko/desktop-backend.md) |

Language: 繁體中文


這門語言本身不做任何 I/O。腳本對機器所做的一切——打一個鍵、移動指標、讀取
一個像素、查看一個視窗、讀取剪貼簿、呼叫一個程式庫——都經過同一個 trait，
而實作它的 crate 是 `ahk-box`。那份實作就是本文的主題。

簡短版本，也是該先讀的版本：**這個後端是一個 Linux 桌面。** 它的鍵盤是
uinput 裝置，它的指標是 uinput 裝置，它的螢幕用 `grim` 讀取，它的對話框是
`zenity`，它的聲音是 `pactl`。在不是 Linux 的主機上，這個 crate 仍然能
編譯，而那些動作每一個都會回答一個原因——當基本操作是核心裝置時是
`NotLinux`，否則就是該基本操作所呼叫外部程式的失敗
（`grim failed: sh: line 0: grim: not found`）。它不會回答錯誤的值，也不會
回答 `false`。那種拒絕是誠實的，也值得知道，但那是這個 box 的答案，而不是
另一臺主機上腳本的答案：Windows、macOS 與 FreeBSD 有回答自己機器的原生後端
（[platforms.md](../../platforms.md)）。

檔案、網路（`curl`）與原生呼叫（主機本身的程式庫）是程式的，而不是桌面
的；在其他主機上，原生後端也會回答其餘的部分。

這個 box 也帶有 **GUI 與選單**（透過視窗的 GTK 輔助程式）、**工作階段的
物件模型**（D-Bus，其物件是 `DBusObject`，以及 box 的客體，供僅存在於
Windows 的 `ProgID` 使用）、**X11 的訊息與事件**，以及**行程記憶體的讀取**
（`/proc/self/mem`）。這些在本文末尾描述。

## 深入章節

- [能力、輸入、視窗、熱鍵與 GUI](../../backend/capabilities.md) — 鍵盤、指標、螢幕、視窗、剪貼簿、聲音、對話框、檔案、網路、裝置行程、熱鍵、X11 訊息/事件，以及 GTK GUI/選單
- [原生呼叫、變數、COM/D-Bus、Wayland/XKB 與記憶體](../../backend/native-and-ipc.md) — `DllCall`、Win32 程式庫對應、機器與環境變數、原生 COM shim 與 `DBusObject`、通用 XKB/Wayland/AT-SPI2，以及 `/proc/self/mem`
- [windows-backend.md](../../windows-backend.md) 與 [desktop-backend-windows.md](desktop-backend-windows.md) — 原生 Windows 後端的細節
- [platforms.md](../../platforms.md) — 橫跨 Linux、Windows、macOS 與 FreeBSD 的平台矩陣

## 十七項能力

`ahk::desktop::Desktop` 是十七個 trait 的總和，本身沒有任何方法。一個桌面
會寫出它擁有的那些，而它沒寫出的方法會退回預設；大多數預設會以
「this desktop cannot ...」這樣的句子拒絕，少數則回答機器未表態時的空值。

| Trait | 用途 | 這個 box 是否實作 |
| --- | --- | --- |
| `Keyboard` | 輸入文字、按鍵、按住鍵、讀取哪些鍵被按下。 | 是，使用 uinput。 |
| `Pointer` | 點擊、移動、按住與放開按鈕、讀取位置、設定速度與延遲。 | 是，使用絕對座標的 uinput 指標。 |
| `Screen` | 擷取一個區域、讀取一個像素、搜尋一種顏色、讀取螢幕大小。 | 是，使用 `grim`。 |
| `WindowsRead` | 某個視窗是否為作用中、是否存在、作用中視窗的標題。 | 是，透過合成器。 |
| `WindowsChange` | 視窗的變更：移動它、寫入標題、使它成為作用中、關閉它。 | 是，透過合成器。 |
| `Processes` | 執行命令、啟動程式、讀寫環境變數。 | 是，透過 `sh -c`。 |
| `Files` | 所有檔案、資料夾與 ini 操作，以及工作目錄。 | 是，在檔案系統上。 |
| `Clipboard` | 讀取剪貼簿的文字、寫入它。 | 是，使用 `wl-paste` / `wl-copy` 或 `xclip` / `xsel`。 |
| `Timers` | 桌面是否接管計時器。 | 是——而且它並不接管。 |
| `Hotkeys` | 註冊熱鍵、移除熱鍵、列出它們、詢問哪一個被觸發。 | 是，透過監看鍵盤。 |
| `Native` | 呼叫程式庫的函式。 | 是，使用 trampoline。 |
| `Com` | 工作階段的物件模型：另一個程式的物件，以及它的成員。 | 是，使用 D-Bus、v1 的 COM shim，以及供 Windows 的 `ProgID` 使用的客體。 |
| `Sound` | 讀取與設定音量、讀取與設定靜音、播放檔案、播放音調。 | 是，使用 `pactl` 與 `paplay`。 |
| `Machine` | 使用者、電腦、shell、資料夾、版本、語言、提升狀態、閒置時間。 | 是，取自 Linux 機器。 |
| `Dialogs` | 輸入框、檔案選擇、資料夾選擇。 | 是，使用 `zenity`。 |
| `Network` | 下載檔案。 | 是，使用 `curl`。 |
| `Pictures` | 載入圖片、在螢幕上尋找圖片。 | 是，使用 `png` crate 與 `grim`。 |

視窗是兩個 trait 而不是一個：`WindowsRead` 詢問機器，`WindowsChange` 寫入
機器。提出問題的名稱與寫入的名稱不需要機器具備相同的能力，而帶有其中一個的
主機不必也帶有另一個。trait `Windows` 是兩者的總和，本身沒有任何方法：它是
`Desktop` 所帶有的名稱，也是呼叫者所知道的名稱。

這個拆分背後的設計決定就在 trait 本身：一個有鍵盤卻沒有指標的桌面，只針對
指標說明這一點，而要求指標的腳本會被告知為何得不到它。沒有泛用的預設實作，
所以新的實作者要寫出全部十七個，而編譯器會確保沒有遺漏任何一個。

由此得出的規則：**機器無法回答的問題，會帶著原因失敗。** 它不會回答
`false`，也不會回答零。無法判斷正確的視窗是否在前面的腳本必須停下來，因為
把字打到錯誤視窗的腳本，比失敗的腳本更糟。

## 各平台並排對照

方言的名稱在每個平台上都相同。桌面是唯一不同的東西，而且差異很大。

| 領域 | Linux + Wayland（這個 box） | Linux + X11 | FreeBSD | macOS | Windows（這臺工作站） |
| --- | --- | --- | --- | --- | --- |
| 鍵盤 | uinput 裝置，出現需要 4 秒 | 透過 Xlib 的 XTEST，或 uinput | 透過 Xlib 的 XTEST | CoreGraphics 事件，需要輔助使用 | `SendInput`、`WH_JOURNALPLAYBACK`（`SendPlay`）與 user32 的 `BlockInput` |
| 指標 | 絕對座標的 uinput 裝置 | XTEST，尊重伺服器的焦點 | XTEST，尊重伺服器的焦點 | CoreGraphics 事件，需要輔助使用 | user32 的 `SendInput` |
| 螢幕 | `grim` | 透過 Xlib 的 `XGetImage` | 透過 Xlib 的 `XGetImage` | `screencapture`；大小與螢幕從 CoreGraphics 取得 | `BitBlt` 與 `GetDIBits` |
| 視窗的讀取 | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` | Xlib 頂層視窗 | Xlib 頂層視窗 | `CGWindowListCopyWindowInfo` 取得清單與 pid，文字與控制項則取輔助使用的子項 | `EnumWindows` 與 user32 的準則 |
| 腳本的視窗 | 視窗的 GTK 輔助程式 | 視窗的 GTK 輔助程式 | 視窗的 GTK 輔助程式 | Mac 的輔助程式（`helper/ahk-gui-mac.py`），使用與 box 輔助程式相同的 JSON-lines | user32 的視窗 |
| 另一個程式之視窗的變更 | 合成器的 IPC，以及它沒有的原因 | Xlib 頂層清單與 EWMH | Xlib 頂層清單與 EWMH | 輔助使用：`AXPosition`、`AXSize`、`AXTitle`、`AXRaise`，以及關閉與縮放的按鈕 | `EnumWindows` 與 user32 的準則 |
| 剪貼簿 | `wl-paste` / `wl-copy` | `xclip` 或 `xsel`，或原因 | `xclip` 或 `xsel` | `pbpaste` / `pbcopy` | user32 的剪貼簿 |
| 聲音 | `pactl` / `paplay` | 相同的命令 | 主音量與麥克風的音量/靜音使用原生的 `/usr/sbin/mixer`；播放使用 `paplay`/`pw-play`/`play`/`aplay` | CoreAudio、AppleScript 混音器、`afplay` | WASAPI 的端點音量 |
| 對話框 | `zenity` | `zenity` | FreeBSD ports 的 `zenity` / `notify-send` | 選擇器用 `osascript`；訊息的方框由視窗輔助程式繪製，帶有腳本的圖示 | shell 的 `IFileDialog` |
| 檔案 | 檔案系統 | 檔案系統 | 檔案系統 | 檔案系統——可用 | 檔案系統——可用 |
| 網路 | `curl` | `curl` | `curl` | `curl`——可用 | `curl`——可用 |
| 熱鍵 | 監看的 `/dev/input/eventN`（熱鍵、熱字串，透過 `EVIOCGRAB` + `/dev/uinput` 的選擇性 `InputHook`） | 伺服器的 X11 按鍵 + `/dev/input/eventN` 的選擇性 `InputHook` | `XGrabKey` + XInput2（`libXi.so.6` 的 `XI_RawKey*`/`XI_RawButton*`）熱字串與掛鉤按鍵綁定，以及 `XGrabKeyboard` 的選擇性 `InputHook` | Carbon `RegisterEventHotKey` + `CGEventTap` 熱字串與 `InputHook` | `RegisterHotKey` + `WH_KEYBOARD_LL`/`WH_MOUSE_LL` 的 `InputHook` 與熱字串 |
| 原生呼叫 | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym`——可用，使用機器的 trampoline | `LoadLibraryW` / `GetProcAddress`——可用 |
| Windows 的程式庫 | raven | raven | 拒絕：沒有 Windows 的載入器 | 拒絕：沒有 Windows 的載入器 | 直接呼叫；沒有 raven |
| 機器 | Linux 機器 | Linux 機器 | 環境 | Unix 機器 | 環境 |
| 圖片 | `png` + `grim` | `png` + `XGetImage` | `png` | `png` | 檔案用 `png`，螢幕用擷取 |
| 行程的記憶體 | `/proc/self/mem` | `/proc/self/mem` | `/proc/self/mem`，在掛載 procfs 時 | `mach_vm_read_overwrite` 與 `mach_vm_write` | `ReadProcessMemory` |
| 物件模型 | shim、D-Bus 與客體 | shim、D-Bus 與客體 | shim 與 D-Bus | 應用程式的 AppleScript | COM |

這個後端是同一組十七個 trait 的三個實作：

- `LabDesktop`，位於 `ahk-box::desktop` 及其同層模組，是 uinput/Wayland 的
  那一個。它是執行器預設建立的，且在各處都能編譯、在 Linux 上可用。
- `X11Desktop`，位於 `ahk-box::x11`，是 X11 的那一個。它以編譯條件限定於
  Linux 與 FreeBSD，並在 Xlib 與 XTEST 符號可解析時由 `AHK_DESKTOP=x11`
  選用。它是疊加式的：被選用時，`desktop.rs` 中沒有任何東西會改變它的行為。
- `WindowsDesktop`，位於 `ahk-box::windows`，是 Windows 的那一個。它以編譯
  條件限定於 Windows，而執行器在那裡僅憑目標就建立它
  （`crates/ahk-cli/src/main.rs:154-171`）：沒有開關可以挑選它，因為在那裡
  沒有 Linux 桌面可供替代。它的計畫在
  [`windows-backend.md`](../../windows-backend.md)。

Mac 的桌面就是 box 的 `LabDesktop` 加上 macOS 的分支：剪貼簿、螢幕、
對話框、聲音播放與開啟檔案都經過系統的工具，而鍵盤、指標與螢幕是機器的
CoreGraphics（`ahk-box::macos::desktop`）。未被允許張貼事件的行程，會以
輔助使用權限的名稱拒絕，而它按住的鍵會在執行結束時放開。工作階段的視窗與
外部視窗控制項來自 `ahk-box::macos::windows` 與
`ahk-box::macos::accessibility`，熱鍵（Carbon `RegisterEventHotKey`）、
熱字串（`CGEventTap` + `CGEventKeyboardGetUnicodeString`）與即時
`InputHook`（`CGEventTap`）來自 `ahk-box::macos::hotkeys`，聲音來自
`ahk-box::macos::sound`，應用程式自動化來自
`ahk-box::macos::applescript`，行程記憶體來自
`mach_vm_read_overwrite`/`mach_vm_write`，而腳本的 GUI 與快顯選單來自
PyObjC 輔助程式（`helper/ahk-gui-mac.py`）。未被允許張貼事件或讀取螢幕的
行程，會以權限的名稱拒絕，而它按住的鍵、按鈕與熱鍵會在執行結束時釋放。
外部視窗的訊息傳遞、資料夾儲存/名稱選擇器、AppleScript 的物件介面，以及
macOS GUI 輔助程式的每一項操作（`64/64`，0 拒絕）現在都已納入；仍以機器
本身的原因拒絕的，是外部視窗的置頂/透明度/區域（Mac 的輔助使用沒有這類
屬性）。

FreeBSD 的桌面是 `ahk-box::x11` 的 `X11Desktop`，而且在那裡是預設
（`ahk-box::freebsd`）：FreeBSD 沒有 uinput 裝置，而執行器不會在鍵盤拒絕的
桌面上啟動。這兩個桌面是分開的：它們唯一共用的程式碼是 `ahk-box::bsd`，
也就是兩臺機器真正共通的那幾個資料層基本操作（從 `ps` 取得的行程表、
`sockaddr` 的 BSD 佈局、`O_NONBLOCK` 的數值）。那個模組就是共用的全部，
而每個桌面都指明它從中取了什麼，以便兩者可以再藉由刪除一個檔案而分開。

這些名稱在每個平台上都是 v2 的名稱；這棵樹的桌面是 Linux 那一個，而
Windows 那一個回答的是腳本所運行機器上的問題。

FreeBSD 是這個 crate 所提及的另一個主機：它沒有 `/dev/uinput`，所以它就是
X11 後端，別無其他。

### 「失敗」的確切含義

主機沒有的能力不會回答 `false`，也不會回答零。它會以一個句子回答 `Err`，
而執行期把它變成報告的 `error`。腳本可以用 `try` 捕捉它，而客戶端從
`error` 讀出它。

在任何主機上都不是失敗的唯一一件事，是答案真的是「不」的問題：不存在的
視窗是 `Absent`，而 `WinExist` 回答 0；不存在的檔案則是空文字。「不」與
「無法判斷」之間的差別，就是 `WindowAnswer` 列舉的全部重點，也是 Wayland
工作階段上的焦點檢查為什麼是一個像素而不是視窗標題的原因。

## 操作真實的桌面

這個執行期的腳本會做一個人會做的事：

- 它把按鍵打進任何持有焦點的地方；
- 它移動真實的指標，點擊真實的東西；
- 它可以啟動程式，而它們在腳本結束後仍然開著；
- 它可以寫入剪貼簿，而剪貼簿與一切共用；
- 它可以設定機器的音量；
- 它可以向使用者提問並等待回答。

三個習慣讓這件事安全。

**執行前先讀腳本。** 沒有沙箱，也沒有權限提示：打進終端機的
`Send "rm -rf"` 就是一個人親手打的。來自別處的腳本，就是該先讀過的腳本。

**把緊急停止放在心上。** 這次執行可以從外部透過 pid 檔停止，而 pid 檔在
[執行器與報告](../../runner-and-report.md#the-pid-file-and-the-emergency-stop)
中有描述。`--timeout` 旗標與步驟護欄是執行期內部的界限，而兩者都不會停止
一個已經變慢的陳述式。

**檢查焦點，不要假設它。** 把字打到錯誤視窗的腳本，比失敗的腳本更糟。無論
桌面是什麼都有效的三種讀數是 `MouseGetPos`、`PixelGetColor` 與
`PixelSearch`，它們是從合成器所繪製的畫面讀取的。`WinActive` 與
`WinExist` 是視窗層級的問題，而在不公佈焦點的合成器上，答案是原因而不是
猜測。

鍵盤與指標的第一次使用各需要四秒，因為合成器必須收納該裝置。點擊一次並
讀取一個像素的腳本，是一個需要九秒的腳本，而那不是退化：那是裝置身為真實
裝置的代價。

---
