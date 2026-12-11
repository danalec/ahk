# `ClipWait`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v1.1.37.02* · command · Hotkeys, hotstrings, and input

## Description

Waits for the clipboard to hold data.

## Syntax

```ahk
ClipWait Timeout, WaitForAny
```

## Parameters

0..255.

## Return value

Nothing; throws TimeoutError.

## Example

```ahk
ClipWait 2
```

## Related

[`ClipboardAll`](../clipboard/ClipboardAll.md), [`A_Clipboard`](../clipboard/A_Clipboard.md)
