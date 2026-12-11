# `WinMenuSelectItem`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v1.1.37.02* · command · GUI windows and window automation

## Description

Selects a menu item of a window.

## Syntax

```ahk
WinMenuSelectItem WinTitle, Menu, Items...
```

## Parameters

3..255.

## Return value

Nothing.

## Example

```ahk
WinMenuSelectItem "A", , "File", "Open"
```

## Related

[`WinActivate`](WinActivate.md), [`WinExist`](WinExist.md)
