# `EditGetLine`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v2.0.33* · command · GUI windows and window automation

## Description

Reads a line of an edit.

## Syntax

```ahk
S := EditGetLine(N, Control, WinTitle)
```

## Parameters

2..6.

## Return value

The line.

## Example

```ahk
EditGetLine(1, "Edit1")
```

## Related

[`Gui`](Gui.md), [`ControlGetText`](ControlGetText.md)
