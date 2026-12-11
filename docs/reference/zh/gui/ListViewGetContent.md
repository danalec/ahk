# `ListViewGetContent`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

中文（简体）

*AutoHotkey v2.0.33* · command · GUI 窗口与窗口自动化

## 描述

Reads the content of a ListView.

## 语法

```ahk
S := ListViewGetContent(Options, Control, WinTitle)
```

## 参数

0..6.

## 返回值

The text.

## 示例

```ahk
ListViewGetContent("", "SysListView321")
```

## 相关

[`Gui`](Gui.md), [`ControlGetText`](ControlGetText.md)
