# `Buffer`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Deutsch

*AutoHotkey v2.0.33* · class · Aufrufe nativer Funktionen (DllCall)

## Beschreibung

Allocates a block of bytes.

## Syntax

```ahk
Buf := Buffer(Size, Fill)
```

## Parameter

- **Size** — Bytes.
- **Fill** — Initial byte value.

## Rückgabewert

A Buffer with Ptr/Size/__Item.

## Beispiel

```ahk
b := Buffer(16, 0)
```

## Verwandt

[`NumGet`](NumGet.md), [`NumPut`](NumPut.md), [`StrGet`](../core/StrGet.md)
