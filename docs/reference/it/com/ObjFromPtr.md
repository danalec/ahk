# `ObjFromPtr`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Italiano

*AutoHotkey v2.0.33* · function · Automazione COM (ComObject)

## Descrizione

Wraps an object pointer as an object (no addref).

## Sintassi

```ahk
Obj := ObjFromPtr(Ptr)
```

## Parametri

- **Ptr** — The object pointer.

## Valore di ritorno

The object.

## Esempio

```ahk
o := ObjFromPtr(p)
```

## Correlati

[`ObjPtr`](ObjPtr.md), [`ObjFromPtrAddRef`](ObjFromPtrAddRef.md)
