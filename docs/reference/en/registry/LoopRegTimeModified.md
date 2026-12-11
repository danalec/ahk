# `LoopRegTimeModified`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v2.0.33* · variable · Registry APIs

## Description

The last-write time of the current registry key.

## Syntax

```ahk
S := LoopRegTimeModified
```

## Parameters

?.

## Return value

A YYYYMMDDHH24MISS timestamp.

## Example

```ahk
t := LoopRegTimeModified
```

## Related

[`LoopRegKey`](LoopRegKey.md), [`FormatTime`](../time/FormatTime.md)
