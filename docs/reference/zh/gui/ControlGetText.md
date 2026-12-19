# `ControlGetText`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

中文（简体）

*AutoHotkey v1.1.37.02* · command · GUI 窗口与窗口自动化

## 描述

Reads the text of a control.

## 语法

```ahk
T := ControlGetText(Control, WinTitle)
```

## 参数

- **Control** — ClassNN.
- **WinTitle** — The window.

## 返回值

The text.

## 示例

```ahk
t := ControlGetText("Edit1", "ahk_class Notepad")
```

## 相关

[`ControlSetText`](ControlSetText.md), [`WinGetText`](WinGetText.md)
