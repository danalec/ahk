# `ControlFindItem`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v2.0.33* · command · GUI 視窗與視窗自動化

## 描述

Finds an item by text.

## 語法

```ahk
N := ControlFindItem(Text, Control, WinTitle)
```

## 參數

2..6.

## 傳回值

The index or 0.

## 範例

```ahk
ControlFindItem("x", "ListBox1")
```

## 相關

[`ControlSend`](ControlSend.md), [`Gui`](Gui.md)
