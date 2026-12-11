# `ControlGetChoice`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v2.0.33* · command · GUI windows and window automation

## Description

Reads the chosen item of a list.

## Syntax

```ahk
S := ControlGetChoice(Control, WinTitle)
```

## Parameters

1..5.

## Return value

The text.

## Example

```ahk
ControlGetChoice("ComboBox1")
```

## Related

[`ControlSend`](ControlSend.md), [`Gui`](Gui.md)
