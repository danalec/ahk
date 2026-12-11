# `OwnProps`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v2.0.33* · method · `Object` · The objects of the language: Array, Map and Func

## Description

Iterates the own properties of an object.

## Syntax

```ahk
for name, value in Obj.OwnProps()
```

## Parameters

?.

## Return value

The enumerator.

## Example

```ahk
for n, v in o.OwnProps()
```

## Related

[`HasOwnProp`](HasOwnProp.md), [`DefineProp`](DefineProp.md)
