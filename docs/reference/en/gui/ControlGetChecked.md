# `ControlGetChecked`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v2.0.33* · command · GUI windows and window automation

## Description

Reads whether a checkbox is checked.

## Syntax

```ahk
B := ControlGetChecked(Control, WinTitle)
```

## Parameters

1..5.

## Return value

1/0.

## Example

```ahk
ControlGetChecked("CheckBox1")
```

## Related

[`ControlSend`](ControlSend.md), [`Gui`](Gui.md)
