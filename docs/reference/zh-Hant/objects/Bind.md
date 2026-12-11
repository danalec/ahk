# `Bind`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v2.0.33* · method · `Func` · 語言的物件：Array、Map 與 Func

## 描述

Binds arguments to a function, answering a BoundFunc.

## 語法

```ahk
F := Func.Bind(Args...)
```

## 參數

?.

## 傳回值

A BoundFunc.

## 範例

```ahk
f := Func.Bind(1)
```

## 相關

[`BoundFunc`](BoundFunc.md), [`ObjBindMethod`](../com/ObjBindMethod.md)
