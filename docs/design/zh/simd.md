# SIMD 改善了哪些地方，哪些地方没有

| [English](../simd.md) | [Español](../es/simd.md) | [Português (Brasil)](../pt-BR/simd.md) | [Français](../fr/simd.md) | [Italiano](../it/simd.md) | [Polski](../pl/simd.md) | [Türkçe](../tr/simd.md) | [Deutsch](../de/simd.md) | [Русский](../ru/simd.md) | [日本語](../ja/simd.md) | [中文（简体）](simd.md) | [繁體中文](../zh-Hant/simd.md) | [한국어](../ko/simd.md) |

Language: 中文（简体）


本树**没有手写的 SIMD intrinsics**。SIMD 构建带来的每一分收益都来自两处：
LLVM 自动向量化器把紧凑的循环变成向量指令，以及标准库自身的向量化原语
（`str::find` 背后的字节搜索、`memcpy`/`memmove`、UTF 转换）。SIMD 构建通过
提高 CPU 基线来打开它们；它不会新增一条代码路径。

这些构建做的就是这件事：

| 构建 | 标志 | 位置 |
|---|---|---|
| CI 的 `simd` 作业 | `x86-64-v2` / `v3` / `v4`、`neoverse-n1`、`apple-m1` | `.github/workflows/ci.yml` |
| AUR 的 `ahk-git` | `-C target-cpu=native`（在用户的机器上构建） | `packaging/aur-git/PKGBUILD` |
| Nix 的 `ahk-simd` | `x86-64-v3` / `neoverse-n1` / `apple-m1`（可复现） | `flake.nix` |

普通的 `ahk` 软件包仍是可移植的基线（`x86-64`，仅 SSE2）；SIMD 构建是按需
选择的，用可移植性换取速度。`v2` 增加 SSE4.2/popcnt，`v3` 增加
AVX2/FMA/BMI2，`v4` 增加 AVX-512；在 ARM 上，NEON 基线本就已开启，具名的
CPU 再加上更宽的扩展。

下面各节列出热路径是向量化器可加宽循环的那些函数，并给出所在的文件。
这里的收益是一种形态，而不是基准测试：它取决于数据（ASCII 文本可以向量化；
由星平面字符组成的字符串不行，因为一个 `char` 是四个字节，而循环是遍历
码点，不是遍历字节）。

- [文本搜索与替换](#文本搜索与替换)
- [文本扫描与大小写](#文本扫描与大小写)
- [编码转换](#编码转换)
- [集合与内存搬移](#集合与内存搬移)
- [屏幕](#屏幕)
- [SIMD 改善不了的地方](#simd-改善不了的地方)

---

## 文本搜索与替换

`InStr`、`StrReplace`、`StrSplit`（以及 `ks` 扩展的 `find`）都经过
`find_in_sense`（`crates/ahk/src/builtins.rs`）。在区分大小写的意义上，它
就是 `text.find(needle)`——标准库的双向子串搜索，其内部的字节比较是 `core`
中向量化的 `memchr` 式扫描。在 SIMD 基线上，该扫描一次读取 16/32 字节而
不是一个字节，因此收益出现在被搜索文本很长而目标很少见的地方。

不区分大小写的各种意义经过 `find_ignoring_case`，那是对文本做折叠并比较的
循环。它是向量化器可以针对 ASCII 连续段加宽的循环，但折叠会按每个字符的
大小写分支，所以收益比区分大小写的路径小。

`StrReplace` 每替换一次就在文本的剩余部分重复一次搜索，因此它继承搜索的
收益，并乘以命中的次数。

## 文本扫描与大小写

`StrLen`、`Trim`、`LTrim`/`RTrim`、`StrLower`/`StrUpper` 以及 `StrSplit` 的
拆分，都是对字符串的字符或字节的扫描（`crates/ahk/src/builtins.rs`）。
`Trim` 的空白判断与 ASCII 大小写折叠是向量化器可以加宽的字节谓词；
`StrLen` 对 UTF-8 字符串的计数是一个解码循环，在 ASCII 连续段（每字符一个
字节）上加宽，遇到多字节序列则回退为标量。

## 编码转换

UTF-8 ↔ UTF-16 的转换（`crates/ahk/src/text16.rs`，以及
`crates/ahk/src/files.rs` 中文件层的编码/解码）是对码元的循环。ASCII 快速
路径——一段低于 0x80 的码元——是做加宽/收窄的复制，向量化器把它变成
pack/unpack 指令，因此读写以 ASCII 为主的文件正是 SIMD 构建划得来的地方。
`text16.rs` 的代理项处理（代表孤立代理项的私用区）是每个码元一次分支，
保持标量。

## 集合与内存搬移

`Array.Clone`、`Array` 的切片、`Join`，以及 `Array`/`Map` 表的增长，都用
`memcpy`/`memmove` 搬移 `Value` 向量，而它们在每一个叫得上名字的基线上都是
SIMD 的。`Sort`（`crates/ahk/src/builtins.rs`）是比较排序：比较本身是标量
的，但元素的搬移与排序键的提取（每项一段文本或一个数字）用的是向量化的
搬移与上面的文本扫描。`Map` 是 `BTreeMap`，所以它的查找是比较树，而不是
SIMD 哈希。

## 屏幕

`PixelSearch` 与 `PixelGetColor` 读取捕获缓冲区并比较像素
（`crates/ahk/src/pictures.rs` 与桌面后端的屏幕部分）。对区域的搜索是把
每个像素与目标颜色按容差比较——一个向量化器可以对缓冲区加宽的循环，因此
区域很大而容差很紧，正是屏幕部分的 SIMD 场景。捕获本身是机器的（`grim`、
`XGetImage`、`BitBlt`），不是本树的，也不受这些标志影响。

## SIMD 改善不了的地方

对其余部分说实话：

- **解释器。**语句的分派、解析、表达式的求值都是有分支的树遍历，不是数据
  并行的循环。SIMD 构建不会让由许多小语句组成的脚本变快。
- **标量数学。**`Abs`、`Floor`、`Ceil`、`Round`、`Mod`、`Sqrt`、`Sin`、
  `Cos`、`Log`、`Exp`（`crates/ahk/src/math.rs`）一次作用于一个数字；
  超越函数那些是 libm 调用。没有可向量化的数组数学，所以除非脚本把它们
  放进向量化器看得见的紧凑循环，收益为零。
- **`Map` 的查找。**`BTreeMap` 是比较树；没有哈希，也没有 SIMD。
- **`Format` 的数字 → 文本。**`format_integer`/`format_float`
  （`crates/ahk/src/builtins.rs`、`crates/ahk/src/float_text.rs`）的位数
  提取是每个数字一个很短的标量循环；单个数字的宽度太小，无法向量化。
- **任何星平面字符密集的东西。**对 `char` 的循环是对四字节码点的循环；
  向量化器的字节技巧适用于 ASCII 快速路径，而不适用于由 emoji 组成的
  字符串。

所以 SIMD 构建对搬移大量字节的脚本划得来——搜索或替换长文本、读写以 ASCII
为主的文件、复制或排序大数组、大块像素区域——而对以控制流与标量算术为主的
脚本毫无作用。CI 的 `simd` 作业构建并测试这些基线，以便这些路径中任何一处
退化都能被抓到；它不宣称循环给不了的速度提升。
