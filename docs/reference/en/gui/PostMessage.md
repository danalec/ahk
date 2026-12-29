# `PostMessage`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v1.1.37.02* · command · GUI windows and window automation

## Description

Posts a message to a window.

## Syntax

```ahk
PostMessage Msg, wParam, lParam, Control, WinTitle
```

## Parameters

1..255.

## Return value

Nothing.

## Example

```ahk
PostMessage 0x100, 0, 0
```

## Related

[`Menu`](Menu.md), [`Gui`](Gui.md), [`OnMessage`](../script/OnMessage.md)
