# Windows 機器的桌面

| [English](../desktop-backend-windows.md) | [Español](../es/desktop-backend-windows.md) | [Português (Brasil)](../pt-BR/desktop-backend-windows.md) | [Français](../fr/desktop-backend-windows.md) | [Italiano](../it/desktop-backend-windows.md) | [Polski](../pl/desktop-backend-windows.md) | [Türkçe](../tr/desktop-backend-windows.md) | [Deutsch](../de/desktop-backend-windows.md) | [Русский](../ru/desktop-backend-windows.md) | [日本語](../ja/desktop-backend-windows.md) | [中文（简体）](../zh/desktop-backend-windows.md) | [繁體中文](desktop-backend-windows.md) | [한국어](../ko/desktop-backend-windows.md) |

Language: 繁體中文


Windows 機器的桌面住在 crate `ahk-box` 裡，位於
`crates/ahk-box/src/windows/` 資料夾。crate `ahk-box` 是這棵樹的 box：回答
機器的後端都住在裡面，而 Windows 的那一個與實驗室的那一個（`x11.rs`）住在
一起。

這個桌面回答 crate `ahk` 的十七個 trait：`Machine`、`WindowsRead`、
`WindowsChange`、`Keyboard`、`Pointer`、`Screen`、`Processes`、`Files`、
`Clipboard`、`Timers`、`Hotkeys`、`Native`、`Com`、`Sound`、`Dialogs`、
`Network` 與 `Pictures`。它們的總和就是 trait `Desktop`，而腳本透過它與
機器對話。

後端的量度就是原始碼本身：

```
python scripts/what-windows-refuses.py
```

它讀取 crate `ahk` 的 trait 與 Windows 機器的桌面，並說明有多少方法已納入、
哪些沒有。這棵樹的機器所給的答案：**397 個中的 391 個**。

## 各項能力回答什麼

| 能力 | 它回答什麼 |
| --- | --- |
| `Machine` | 使用者的名稱、電腦的名稱、shell 的名稱、程式的路徑、系統的版本、使用者的語言、機器的資料夾、程式的資料夾、Windows 的資料夾、磁碟機及其標籤與序號、登錄檔、閒置時間、執行緒編號、托盤圖示 |
| `Windows` | 視窗的標題、它們的類別、它們的位置、它們的大小、某個視窗的行程、焦點的視窗、某個位置的視窗、某個視窗的啟用狀態、某個視窗的置頂、視窗的控制項、腳本的視窗 |
| `Keyboard` | 文字的輸入、按鍵的按下、按鍵的狀態、鎖定鍵的狀態、鎖定鍵的燈號、鍵盤的配置 |
| `Pointer` | 點擊、按鈕、移動、指標的位置、游標的形狀、指標的裁剪 |
| `Screen` | 螢幕的擷取、像素的顏色、螢幕的大小、它的縮放、螢幕及其工作區、正在移動的視窗、機器的工具提示 |
| `Processes` | 行程的家族、程式的執行、程式的啟動、腳本寫入其中的執行、機器的環境 |
| `Files` | 讀取、寫入、複製、移動、刪除、資料夾、屬性、時間、`.ini`、檔案的清單、路徑、資源回收筒、捷徑 |
| `Clipboard` | 機器文字的讀取與寫入 |
| `Timers` | 計時器是這棵樹的：桌面並不接管它們 |
| `Hotkeys` | 按鍵組合的註冊，以及哪些被觸發 |
| `Native` | 呼叫機器程式庫的函式 |
| `Com` | 機器登錄檔的類別、它所建立的物件、它們的介面、它們的值，以及其中一個的方法 |
| `Sound` | 嗶聲、檔案的播放、音效裝置的名稱、某個裝置的音量與是否靜音；這些裝置是機器的 COM |
| `Dialogs` | 腳本的輸入方框；檔案的選擇器是機器的 shell |
| `Network` | 機器的位址與檔案的下載 |
| `Pictures` | 圖片的載入與在螢幕中搜尋圖片 |

## 量測

沒有量測的規則只是意見。這些是這棵樹的機器的量測，而後端的回答帶著它們：

- **機器的通用控制項不回答。** 樹狀檢視的類別是機器的類別——
  `SysTreeView32`——而它的訊息不回答：機器給的失敗是數字 6。清單檢視
  （`SysListView32`）與索引標籤（`SysTabControl32`）也是如此。系統程式庫
  擁有的控制項——按鈕、編輯框、清單方塊與下拉式方塊——會回答，而腳本的樹
  就是用它們建起來的。

- **機器會建立 COM 的類別。** 檔案選擇器的類別在機器的登錄檔中——
  `HKEY_CLASSES_ROOT\CLSID\{DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7}`——而
  機器會建立它，另存新檔的選擇器也是
  （`{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}`）。這棵樹長久以來都以數字
  `0x80040154`（REGDB_E_CLASSNOTREG）拒絕這兩者，而那拒絕是這棵樹自己
  的：類別編號的第十個位元組是 `0x1A`，而機器上是 `0xA1`。這些位元組是在
  `comdlg32.dll` 自己的類別表中量測的，其中檔案選擇器的類別是四個中的
  第一個。

- **COM 的 apartment 屬於執行緒。** 這棵樹曾以數字 `0x800401F0`
  （CO_E_NOTINITIALIZED）拒絕，因為它為整個程式只取一次 apartment，而且是
  在一個不是建立該物件的執行緒上。apartment 是由要求它的執行緒取得，而
  `0x800401F0` 的拒絕已經消失（在這棵樹的機器上量測）。

- **程式的架構不是 COM 拒絕的原因。** 三十二位元的程式與六十四位元的程式
  以相同的數字拒絕相同的類別，而機器在 C 程式、Rust 程式與 C# 程式中也以
  相同方式拒絕它們：決定的是類別的編號，而不是架構（在這棵樹的機器上
  量測）。

- **機器會建立它自己 shell 的類別。** 類別 `CLSID_Shell`
  （`{13709620-C279-11CE-A49E-4445-5354-0000}`，即 *Shell Automation
  Service*）在機器的登錄檔中，而一個普通的程式就能建立它。這棵樹曾把那個
  編號的兩個位元組弄錯——最後四個中的第五與第六個是 `0x35, 0x40`，而機器
  上是 `0x53, 0x54`——機器便以數字 `0x80040154` 拒絕它。這棵樹的位元組是
  照登錄檔機碼的*名稱*讀的（`{13709620-C279-11CE-A49E-444553540000}`），
  而名稱是文字：它的轉錄是這棵樹的東西，機器則把真相保存在它的表裡。

- **shell 的類別表才是真相所在。** 機器的 `shell32.dll` 有一張它所服務的
  類別表，而 shell 的類別是其中第三十四個。對機器 `DllGetClassObject` 的
  反編譯（用 kuna）說明了那張表怎麼讀：每個項目在 `+0x10` 有它編號的
  指標，而比較是逐位元組進行的。第三十四個項目是
  `20 96 70 13 79 C2 CE 11 A4 9E 44 45 53 54 00 00`——那就是程式傳入表中
  編號而不是自己的編號時，機器給的答案。

- **機器的捷徑由機器的 shell 建立。** 連結的類別由機器的 `shell32.dll`
  提供給普通程式，而 shell 建立的檔案會被機器讀回，欄位就是當初給它的那些
  （在這棵樹的機器上量測）。

- **音效裝置是機器的 COM，而機器有六個播放、六個錄音**（在這棵樹的機器上
  量測）。它們的類別是 *MMDeviceEnumerator class*——
  `HKEY_CLASSES_ROOT\CLSID\{BCDE0395-E52F-467C-8E3D-C4579291692E}`——而
  機器會建立它。裝置的名稱是它的 `PKEY_Device_FriendlyName` 屬性
  （"Speakers"、"Microphone"、"Realtek Digital Output"），而它的音量與
  靜音是 `IAudioEndpointVolume` 的主控。

- **裝置的數量來自呼叫者給的位置。** `IMMDeviceCollection::GetCount` 以
  機器的數字回答，並把數量寫進呼叫者的位置；這棵樹曾把它當成自己回答數量
  的方法來呼叫，機器便把數量寫到一個不存在的位置——這棵樹讀到了什麼都不是
  的數字，並判定鏈條斷了（在這棵樹的機器上量測）。

- **裝置的形狀是 v2.0.33 的那一種。** 空名稱的裝置是系統的裝置，數字是該
  裝置在機器所有裝置清單中的位置，而名稱是名稱以它開頭的第一個裝置——v2
  的比較是前綴，且不在意大小寫。這個形狀是在 v2.0.33 的原始碼中讀到的
  （參考樹的 `source/lib/sound.cpp`），而這棵樹遵循它。

- **同時開啟許多裝置的音量，會讓機器的聲音斷續。** 一個裝置的音量是音效
  服務的工作，而十二個一起就會斷續（在這棵樹的機器上量測）。
  裝置是惰性的：名稱在被問時才讀，音量在被問時才開啟。

- **走訪登錄檔的類別要花 130 毫秒，而這棵樹曾每個類別走一次。** 類別的樹有
  8016 個機碼。測試曾一次在數個執行緒中多次要求它，機器便斷續了。現在走訪
  只做一次，藏在一個鎖後面：第一次查詢花 214 毫秒，其餘的只花奈秒（在這棵
  樹的機器上量測）。

- **機器會建立 COM 的物件，而類別是它登錄檔中的那些。** 類別是 `ProgID`
  或 `CLSID` 的文字，介面是 `IID` 的文字——腳本沒說時就是 `IDispatch`。
  這些編號是從機器讀來的，從不手寫（在這棵樹的機器上量測）。

- **失敗的字句是 `FormatMessage` 的字句。** v2 寫出機器的數字與字句，而這
  棵樹寫的相同：`0x80070057` 是 "The parameter is incorrect."，
  `0x80040154` 是 "Class not registered"（在這棵樹的機器上量測）。

- **物件的方法依它在表中的位置被呼叫。** 只有物件的那個方法是 `AddRef`——
  表中的第二個——而它回答參考的數量（在這棵樹的機器上量測）。

- **音效裝置的介面是一個指標，機器沒有時就是零。** `SoundGetInterface`
  詢問裝置的 `QueryInterface`，機器拒絕時則詢問它的 `Activate`；答案是該
  指標，而不存在的介面則是零（在這棵樹的機器上量測）。

- **物件的類別與介面來自機器。** `ComObjType` 向 `IDispatch` 的型別資訊
  詢問 `Name` 與 `IID`，並向類別的資訊——機器的型別程式庫所給的——詢問
  `Class` 與 `CLSID`（在這棵樹的機器上量測）。`Scripting.FileSystemObject`
  的物件帶有介面 `{2A0B9D10-4B87-11D3-A97A-00104B365C9F}` 與類別
  `{0D43FE01-F093-11CF-8940-00A0C9054228}`，兩者都是這臺機器登錄檔的
  編號。

- **物件的成員是機器的 `IDispatch`。** 名稱送到 `GetIDsOfNames`，編號送到
  `Invoke`；引數是反序來的——最後一個在前——而寫入用負三的
  `DISPID_PROPERTYPUT` 指名它的值。答案是機器留下的 `VARIANT`，而機器
  擁有它的記憶體（在這棵樹的機器上量測：`o.readyState` 給四，
  `o.async := true` 回給一，`o.loadXML` 給一）。空的 `DISPPARAMS` 會讓
  `MSXML2.DOMDocument` 倒下：即使沒有引數，機器也要一個真的。

- **物件的事件把腳本帶到機器的呼叫。** `ComObjConnect` 在機器的型別程式庫
  中走訪物件的類別，取旗標為預設與來源的實作——一與二、三——找到該介面
  編號的連接點，並把 `sink` 交給它的 `Advise`。`sink` 是在堆積上建立的
  `IDispatch`；它的 `Invoke` 從事件介面的型別資訊取得成員的名稱，並把事件
  放進桌面在腳本陳述式之間與 `Sleep` 之內讀取的佇列。在這棵樹的機器上端到
  端量測：`MSXML2.DOMDocument` 的物件把 `onreadystatechange` 觸發進
  `sink`，而腳本的函式 `Eonreadystatechange` 執行——連接的前綴加上成員的
  名稱——並以事件的來源物件作為參數。機器要 `sink` 回答事件的介面、型別的
  數量，以及它們的型別資訊：這些被拒絕時，物件什麼都不呼叫。這棵樹曾把
  表中方法的讀取少了一次解參考——它把物件的欄位當成方法的位址——機器的
  事件便在無聲中丟失。

- **連接介面的編號是這臺機器的編號，不是標頭檔的編號。** 機器的登錄檔把
  `{B196B283-...}` 命名為 `IProvideClassInfo`、`{B196B284-...}` 命名為
  `IConnectionPointContainer`、`{B196B286-...}` 命名為
  `IConnectionPoint`，而機器的物件對這些編號回答 `QueryInterface`（在這棵
  樹的機器上量測）。這棵樹從機器讀取它們；
  它先前憑記憶手寫的編號是另一個家族，機器全都拒絕了。
- **系統的版本** 是 `10.0.26300`，而電腦的名稱是 `RAPHAEL`：執行器真的在
  回答機器。

- **指標的速度與延遲是腳本的設定。** `SetDefaultMouseSpeed` 與
  `SetMouseDelay` 帶有 v2.0.33 原始碼的 `g->DefaultMouseSpeed` 與
  `g->MouseDelay`，而這棵樹保持相同：這棵樹的機器以 `SendInput` 送出，而
  原始碼說 `SendInput` 忽略這兩項設定——"Mouse speed (aSpeed) is ignored
  for SendInput/Play mode: the mouse always moves instantaneously" 與
  `DoMouseDelay()` "Inserts delay for all modes except SendInput, for which
  it does nothing"（`source/keyboard_mouse.cpp`）。在這棵樹的機器上量測，
  `SetDefaultMouseSpeed(5)` 回答 `2`，`SetMouseDelay(20)` 回答 `10`——
  v2 的預設值——而速度 3 的 `MouseMove` 一次就移動到位。

- **磁碟機的標籤由機器寫入。** `DriveSetLabel` 是磁碟機根目錄的
  `SetVolumeLabelW`，而空標籤是文字的空指標——那就是機器拿走標籤的方式。
  在這棵樹的機器上量測：不存在的磁碟機以它的字句回答，"(3) The system
  cannot find the path specified."

## 帶著原因的拒絕

這棵樹的規則：拒絕帶著原因，從不帶 `false`。

剩下的拒絕有五個，而每一個都說明缺什麼：

- `WindowsRead` 的 `control_get_items` 與 `control_get_choice`，以及
  `WindowsChange` 的 `control_choose_index`——另一個程式視窗中清單形狀的
  控制項，回答空集合而不是它的項目；
- `WindowsChange` 的 `menu_add_rtl` 與 `menu_show_wait`——從右到左選單的
  這兩項操作尚未寫出。

搖桿已納入：它的狀態來自 `winmm.dll`（`joyGetPosEx`），而 `winmm` 不認識的
控制器——較新型的錯誤 165——則透過 `XInputGetState`（`xinput1_4.dll`、
`xinput1_3.dll`、`xinput9_1_0.dll`）讀取。兩者都不是的那一個回答空文字。

機器的工具提示、郵件與磁碟機都已納入：`tooltip_show` 建立自己的視窗，
`send_mail` 透過 `TcpStream` 說 SMTP，而
`drive_eject`/`lock`/`unlock`/`retract` 經過 `DeviceIoControl`。

## 下限

- 這棵樹的機器是 Windows 11（版本 `10.0.26300`）。
- CI 的閘門會為三十二位元的 Windows（`i686-pc-windows-msvc`）建置整個
  工作區，而 Linux box 的閘門會執行這棵樹的測試、clippy 與格式化。
- 執行器與桌面的測試帶有第六版通用控制項的 manifest：舊版的樹狀檢視只說
  舊的語言，而腳本的文字是寬字元。manifest 位於 `ahk.manifest`，而執行器
  與桌面的建置腳本把它交給 Microsoft 的連結器。
