# `RawRead`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v2.0.33* · method · `File` · File and directory operations

## Description

Reads raw bytes into a Buffer/variable.

## Syntax

```ahk
N := File.RawRead(Var, Bytes)
```

## Parameters

?.

## Return value

The bytes read.

## Example

```ahk
n := f.RawRead(buf, 16)
```

## Related

[`File`](File.md), [`RawWrite`](RawWrite.md), [`Buffer`](../native/Buffer.md)
