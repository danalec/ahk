# `ObjFromPtrAddRef`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v2.0.33* · function · COM 自動化 (ComObject)

## 描述

Wraps an object pointer and adds a reference.

## 語法

```ahk
Obj := ObjFromPtrAddRef(Ptr)
```

## 參數

- **Ptr** — The pointer.

## 傳回值

The object with a reference.

## 範例

```ahk
o := ObjFromPtrAddRef(p)
```

## 相關

[`ObjFromPtr`](ObjFromPtr.md), [`ObjRelease`](ObjRelease.md)
