# `Bind`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v2.0.33* · method · `Func` · The objects of the language: Array, Map and Func

## Description

Binds arguments to a function, answering a BoundFunc.

## Syntax

```ahk
F := Func.Bind(Args...)
```

## Parameters

?.

## Return value

A BoundFunc.

## Example

```ahk
f := Func.Bind(1)
```

## Related

[`BoundFunc`](BoundFunc.md), [`ObjBindMethod`](../com/ObjBindMethod.md)
