# `WinGetProcessPath`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v2.0.33* · command · GUI 視窗與視窗自動化

## 描述

The executable path of a window's process.

## 語法

```ahk
S := WinGetProcessPath(WinTitle)
```

## 參數

0..4.

## 傳回值

The path.

## 範例

```ahk
WinGetProcessPath("A")
```

## 相關

[`WinActivate`](WinActivate.md), [`WinExist`](WinExist.md)
