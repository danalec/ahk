# `CallbackCreate`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v2.0.33* · command · Hotkeys, hotstrings, and input

## Description

Creates a callback address for a function (ks).

## Syntax

```ahk
P := CallbackCreate(Func, Options, ParamCount)
```

## Parameters

1..3.

## Return value

The address.

## Example

```ahk
p := CallbackCreate(Fn)
```

## Related

[`RegisterCallback`](../gui/RegisterCallback.md), [`CallbackFree`](CallbackFree.md), [`DllCall`](../native/DllCall.md)
