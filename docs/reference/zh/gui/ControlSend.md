# `ControlSend`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

中文（简体）

*AutoHotkey v1.1.37.02* · command · GUI 窗口与窗口自动化

## 描述

Sends keystrokes to a control without activating the window.

## 语法

```ahk
ControlSend Keys, Control, WinTitle
```

## 参数

- **Keys** — The keystrokes.
- **Control** — The control (ClassNN).
- **WinTitle** — The window.

## 返回值

Nothing.

## 示例

```ahk
ControlSend "hello", "Edit1", "ahk_class Notepad"
```

## 相关

[`Send`](../input/Send.md), [`ControlSetText`](ControlSetText.md)
