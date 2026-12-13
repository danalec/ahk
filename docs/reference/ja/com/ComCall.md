# `ComCall`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

日本語

*AutoHotkey v2.0.33* · function · COM 自動化 (ComObject)

## 説明

Calls a COM method by its vtable index.

## 構文

```ahk
R := ComCall(Index, Obj, Args..., "ReturnType")
```

## パラメータ

- **Index** — The vtable slot.
- **Obj** — The COM object.
- **Args** — Type/value pairs.

## 戻り値

The return value.

## 備考

On Linux the D-Bus model has no vtable index; refuses with the reason.

## 例

```ahk
ComCall(0, obj, "Ptr")
```

## 関連

[`ComObject`](ComObject.md), [`ComObjQuery`](ComObjQuery.md)
