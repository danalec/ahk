# `ControlGet`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v1.1.37.02* · command · Hotkeys, hotstrings, and input

## Description

Reads a control property (v1).

## Syntax

```ahk
ControlGet Out, Cmd, Value, Control, WinTitle
```

## Parameters

2..255.

## Return value

Nothing.

## Example

```ahk
ControlGet t, "Text", , "Edit1"
```

## Related

[`ControlSend`](../gui/ControlSend.md), [`Gui`](../gui/Gui.md)
