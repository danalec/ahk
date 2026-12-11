# `ObjFromPtrAddRef`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

日本語

*AutoHotkey v2.0.33* · function · COM 自動化 (ComObject)

## 説明

Wraps an object pointer and adds a reference.

## 構文

```ahk
Obj := ObjFromPtrAddRef(Ptr)
```

## パラメータ

- **Ptr** — The pointer.

## 戻り値

The object with a reference.

## 例

```ahk
o := ObjFromPtrAddRef(p)
```

## 関連

[`ObjFromPtr`](ObjFromPtr.md), [`ObjRelease`](ObjRelease.md)
