# `CallbackCreate`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

日本語

*AutoHotkey v2.0.33* · command · ホットキー、ホット文字列、入力

## 説明

Creates a callback address for a function (ks).

## 構文

```ahk
P := CallbackCreate(Func, Options, ParamCount)
```

## パラメータ

1..3.

## 戻り値

The address.

## 例

```ahk
p := CallbackCreate(Fn)
```

## 関連

[`RegisterCallback`](../gui/RegisterCallback.md), [`CallbackFree`](CallbackFree.md), [`DllCall`](../native/DllCall.md)
