# `RawRead`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Русский

*AutoHotkey v2.0.33* · method · `File` · Операции с файлами и каталогами

## Описание

Reads raw bytes into a Buffer/variable.

## Синтаксис

```ahk
N := File.RawRead(Var, Bytes)
```

## Параметры

?.

## Возвращаемое значение

The bytes read.

## Пример

```ahk
n := f.RawRead(buf, 16)
```

## См. также

[`File`](File.md), [`RawWrite`](RawWrite.md), [`Buffer`](../native/Buffer.md)
