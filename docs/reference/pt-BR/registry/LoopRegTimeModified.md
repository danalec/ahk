# `LoopRegTimeModified`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Português (Brasil)

*AutoHotkey v2.0.33* · variable · APIs do registro

## Descrição

The last-write time of the current registry key.

## Sintaxe

```ahk
S := LoopRegTimeModified
```

## Parâmetros

?.

## Valor de retorno

A YYYYMMDDHH24MISS timestamp.

## Exemplo

```ahk
t := LoopRegTimeModified
```

## Relacionados

[`LoopRegKey`](LoopRegKey.md), [`FormatTime`](../time/FormatTime.md)
