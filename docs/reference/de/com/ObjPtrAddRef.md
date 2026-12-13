# `ObjPtrAddRef`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Deutsch

*AutoHotkey v2.0.33* · function · COM-Automatisierung (ComObject)

## Beschreibung

The pointer of an object, adding a reference.

## Syntax

```ahk
P := ObjPtrAddRef(Obj)
```

## Parameter

- **Obj** — The object.

## Rückgabewert

The pointer with a reference.

## Beispiel

```ahk
p := ObjPtrAddRef(o)
```

## Verwandt

[`ObjPtr`](ObjPtr.md), [`ObjRelease`](ObjRelease.md)
