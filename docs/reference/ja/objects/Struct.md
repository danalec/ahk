# `Struct`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

日本語

*KeySharp* · class · 言語のオブジェクト: Array、Map、Func

## 説明

A view of memory at a place, of a type asked for (ks).

## 構文

```ahk
s := Struct(Ptr, Type)
```

## パラメータ

?.

## 戻り値

A Struct with At/Size.

## 例

```ahk
s := Struct(p, "Int")
```

## 関連

[`Buffer`](../native/Buffer.md), [`NumGet`](../native/NumGet.md)
