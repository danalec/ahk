# `ListViewGetContent`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v2.0.33* · command · GUI 視窗與視窗自動化

## 描述

Reads the content of a ListView.

## 語法

```ahk
S := ListViewGetContent(Options, Control, WinTitle)
```

## 參數

0..6.

## 傳回值

The text.

## 範例

```ahk
ListViewGetContent("", "SysListView321")
```

## 相關

[`Gui`](Gui.md), [`ControlGetText`](ControlGetText.md)
