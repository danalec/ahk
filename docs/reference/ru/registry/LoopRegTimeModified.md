# `LoopRegTimeModified`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Русский

*AutoHotkey v2.0.33* · variable · API реестра

## Описание

The last-write time of the current registry key.

## Синтаксис

```ahk
S := LoopRegTimeModified
```

## Параметры

?.

## Возвращаемое значение

A YYYYMMDDHH24MISS timestamp.

## Пример

```ahk
t := LoopRegTimeModified
```

## См. также

[`LoopRegKey`](LoopRegKey.md), [`FormatTime`](../time/FormatTime.md)
