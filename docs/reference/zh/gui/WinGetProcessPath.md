# `WinGetProcessPath`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

中文（简体）

*AutoHotkey v2.0.33* · command · GUI 窗口与窗口自动化

## 描述

The executable path of a window's process.

## 语法

```ahk
S := WinGetProcessPath(WinTitle)
```

## 参数

0..4.

## 返回值

The path.

## 示例

```ahk
WinGetProcessPath("A")
```

## 相关

[`WinActivate`](WinActivate.md), [`WinExist`](WinExist.md)
