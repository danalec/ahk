# `VarSetStrCapacity`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v2.0.33* · function · Native function calls (DllCall)

## Description

Sets the capacity of a variable's string buffer (or frees it).

## Syntax

```ahk
VarSetStrCapacity Var, Capacity
```

## Parameters

- **Var** — The variable.
- **Capacity** — Chars; -1 frees.

## Return value

Nothing.

## Example

```ahk
VarSetStrCapacity s, 1024
```

## Related

[`StrLen`](../core/StrLen.md), [`Buffer`](Buffer.md)
