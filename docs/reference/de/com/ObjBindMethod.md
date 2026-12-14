# `ObjBindMethod`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Deutsch

*AutoHotkey v1.1.37.02* · function · COM-Automatisierung (ComObject)

## Beschreibung

Binds an object to a method, answering a BoundFunc.

## Syntax

```ahk
F := ObjBindMethod(Obj, Method, BoundArgs...)
```

## Parameter

- **Obj** — The object.
- **Method** — The method name.
- **BoundArgs** — Leading args.

## Rückgabewert

A BoundFunc.

## Beispiel

```ahk
f := ObjBindMethod(o, "m", 1)
```

## Verwandt

[`Func`](../objects/Func.md), [`BoundFunc`](../objects/BoundFunc.md)
