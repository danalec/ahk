# `VarSetStrCapacity`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Türkçe

*AutoHotkey v2.0.33* · function · Yerel işlev çağrıları (DllCall)

## Açıklama

Sets the capacity of a variable's string buffer (or frees it).

## Sözdizimi

```ahk
VarSetStrCapacity Var, Capacity
```

## Parametreler

- **Var** — The variable.
- **Capacity** — Chars; -1 frees.

## Dönüş değeri

Nothing.

## Örnek

```ahk
VarSetStrCapacity s, 1024
```

## İlgili

[`StrLen`](../core/StrLen.md), [`Buffer`](Buffer.md)
