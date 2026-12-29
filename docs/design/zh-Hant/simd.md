# SIMD 改善了什麼，以及沒有改善什麼

| [English](../simd.md) | [Español](../es/simd.md) | [Português (Brasil)](../pt-BR/simd.md) | [Français](../fr/simd.md) | [Italiano](../it/simd.md) | [Polski](../pl/simd.md) | [Türkçe](../tr/simd.md) | [Deutsch](../de/simd.md) | [Русский](../ru/simd.md) | [日本語](../ja/simd.md) | [中文（简体）](../zh/simd.md) | [繁體中文](simd.md) | [한국어](../ko/simd.md) |

Language: 繁體中文


這棵樹**沒有手寫的 SIMD intrinsic**。SIMD 建置的每一分收益都來自兩個地方：
LLVM 自動向量化器把緊湊的迴圈變成向量指令，以及標準函式庫自己的向量化
基本操作（`str::find` 背後的位元組搜尋、`memcpy`/`memmove`、UTF 轉換）。
SIMD 建置透過提高 CPU 基準來開啟這些能力；它不會新增一條程式碼路徑。

這些建置就是這麼做的：

| 建置 | 旗標 | 位置 |
|---|---|---|
| CI 的 `simd` 工作 | `x86-64-v2` / `v3` / `v4`, `neoverse-n1`, `apple-m1` | `.github/workflows/ci.yml` |
| AUR `ahk-git` | `-C target-cpu=native`（在使用者的機器上建置） | `packaging/aur-git/PKGBUILD` |
| Nix `ahk-simd` | `x86-64-v3` / `neoverse-n1` / `apple-m1`（可重現） | `flake.nix` |

單純的 `ahk` 套件維持可攜的基準（`x86-64`，僅 SSE2）；SIMD 建置是選用的，
以可攜性換取速度。`v2` 加入 SSE4.2/popcnt，`v3` 加入 AVX2/FMA/BMI2，
`v4` 加入 AVX-512；在 ARM 上，NEON 基準本來就已開啟，而指定的 CPU 會加入
更寬的擴充。

以下各節列出其熱路徑是向量化器可以加寬的迴圈的函式，並附上容納它的檔案。
收益是一種形狀，不是基準測試：它取決於資料（ASCII 文字會向量化；由星際
字元組成的字串則不會，因為 `char` 是四個位元組，而迴圈走的是碼點，不是
位元組）。

- [文字搜尋與取代](#文字搜尋與取代)
- [文字掃描與大小寫](#文字掃描與大小寫)
- [編碼](#編碼)
- [集合與記憶體搬移](#集合與記憶體搬移)
- [螢幕](#螢幕)
- [SIMD 沒有改善什麼](#simd-沒有改善什麼)

---

## 文字搜尋與取代

`InStr`、`StrReplace`、`StrSplit`（以及 `ks` 擴充的 `find`）都經過
`find_in_sense`（`crates/ahk/src/builtins.rs`）。在區分大小寫的意義下，它
就是 `text.find(needle)`——標準函式庫的雙向子字串搜尋，其內部的位元組比較
就是 `core` 中向量化的 `memchr` 式掃描。在 SIMD 基準上，該掃描一次讀取
16/32 位元組而不是一個位元組，所以長被搜尋字串配上罕見的針，就是收益顯現
的地方。

不區分大小寫的意義則經過 `find_ignoring_case`，那是對文字做折疊再比較的
迴圈。這是向量化器可以為 ASCII 段落加寬的迴圈，但折疊會依每個字元的大小寫
分支，所以收益比區分大小寫的路徑小。

`StrReplace` 每取代一次就對其餘文字重複一次搜尋，所以它繼承搜尋的收益，
再乘上命中次數。

## 文字掃描與大小寫

`StrLen`、`Trim`、`LTrim`/`RTrim`、`StrLower`/`StrUpper` 與 `StrSplit` 的
切分，都是對字串的字元或位元組做掃描（`crates/ahk/src/builtins.rs`）。`Trim`
的空白測試與 ASCII 大小寫折疊是向量化器會加寬的位元組謂詞；`StrLen` 對
UTF-8 字串的計數則是解碼迴圈，在 ASCII 段落（每個字元一個位元組）上會
加寬，遇到多位元組序列則退回純量處理。

## 編碼

UTF-8 ↔ UTF-16 的轉換（`crates/ahk/src/text16.rs`，以及
`crates/ahk/src/files.rs` 中檔案層的編碼/解碼）是對碼單元的迴圈。ASCII
快速路徑——一段低於 0x80 的單元——是帶加寬/收窄的複製，向量化器會把它變成
pack/unpack 指令，所以讀寫以 ASCII 為主的檔案，就是 SIMD 建置划算的地方。
`text16.rs` 的代理項處理（代表孤立代理項的私用區）是每個單元一次分支，
維持純量。

## 集合與記憶體搬移

`Array.Clone`、`Array` 的切片、`Join`，以及 `Array`/`Map` 表的成長，都用
`memcpy`/`memmove` 搬移 `Value` 向量，而這在任何值得一提的基準上都是 SIMD。
`Sort`（`crates/ahk/src/builtins.rs`）是比較排序：比較本身是純量的，但元素
的搬移與排序鍵的取出（每個項目一段文字或一個數字）會用到上面那些向量化
搬移與文字掃描。`Map` 是 `BTreeMap`，所以它的查詢是比較樹，不是 SIMD 雜湊。

## 螢幕

`PixelSearch` 與 `PixelGetColor` 讀取擷取緩衝區並比較像素
（`crates/ahk/src/pictures.rs` 與桌面的螢幕）。對一個區域的搜尋，是逐像素
與目標顏色加上容差比較——這是向量化器會加寬的緩衝區迴圈，所以大區域配上緊
的容差就是螢幕的 SIMD 案例。擷取本身是機器的（`grim`、`XGetImage`、
`BitBlt`），不是這棵樹的，也不會因旗標而改變。

## SIMD 沒有改善什麼

對其餘部分坦白說：

- **直譯器。** 陳述式的分派、解析、運算式的求值都是有分支的樹走訪，不是
  資料平行的迴圈。SIMD 建置不會讓由許多小型陳述式組成的腳本變快。
- **純量數學。** `Abs`、`Floor`、`Ceil`、`Round`、`Mod`、`Sqrt`、`Sin`、
  `Cos`、`Log`、`Exp`（`crates/ahk/src/math.rs`）一次只作用於一個數字；
  超越函式則是 libm 呼叫。沒有陣列數學可向量化，所以除非腳本把它們餵進
  向量化器看得見的緊湊迴圈，收益是零。
- **`Map` 的查詢。** `BTreeMap` 是比較樹；沒有雜湊，也沒有 SIMD。
- **`Format` 的數字 → 文字。** `format_integer`/`format_float`
  （`crates/ahk/src/builtins.rs`、`crates/ahk/src/float_text.rs`）的數字
  取出，是每個數字一段很短的純量迴圈；單一數字的寬度太小，無法向量化。
- **任何星際字元密集的東西。** 對 `char` 的迴圈是對四位元組碼點的迴圈；
  向量化器的位元組技巧適用於 ASCII 快速路徑，不適用於一串 emoji。

所以 SIMD 建置對搬移大量位元組的腳本是有利的——搜尋或取代長文字、讀寫以
ASCII 為主的檔案、複製或排序大型陣列、大面積像素區域——而對以控制流程與
純量算術為主的腳本則是無效操作。CI 的 `simd` 工作會建置並測試這些基準，
以便捕捉這些路徑中的任何退化；它不會宣稱迴圈給不出的加速。
