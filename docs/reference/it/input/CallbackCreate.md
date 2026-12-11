# `CallbackCreate`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Italiano

*AutoHotkey v2.0.33* · command · Tasti rapidi, stringhe di attivazione e input

## Descrizione

Creates a callback address for a function (ks).

## Sintassi

```ahk
P := CallbackCreate(Func, Options, ParamCount)
```

## Parametri

1..3.

## Valore di ritorno

The address.

## Esempio

```ahk
p := CallbackCreate(Fn)
```

## Correlati

[`RegisterCallback`](../gui/RegisterCallback.md), [`CallbackFree`](CallbackFree.md), [`DllCall`](../native/DllCall.md)
