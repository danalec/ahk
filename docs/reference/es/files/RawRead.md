# `RawRead`

| [English](../../en/index.md) | [Español](../../index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Español

*AutoHotkey v2.0.33* · method · `File` · Operaciones de archivos y directorios

## Descripción

Reads raw bytes into a Buffer/variable.

## Sintaxis

```ahk
N := File.RawRead(Var, Bytes)
```

## Parámetros

?.

## Valor de retorno

The bytes read.

## Ejemplo

```ahk
n := f.RawRead(buf, 16)
```

## Relacionados

[`File`](File.md), [`RawWrite`](RawWrite.md), [`Buffer`](../native/Buffer.md)
