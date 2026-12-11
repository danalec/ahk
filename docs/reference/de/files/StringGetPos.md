# `StringGetPos`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Deutsch

*AutoHotkey v1.1.37.02* · command · Datei- und Verzeichnisoperationen

## Beschreibung

The position of a substring (v1, 0-based).

## Syntax

```ahk
StringGetPos Out, Haystack, Needle
```

## Parameter

3..255.

## Rückgabewert

Nothing; 0-based pos or -1.

## Beispiel

```ahk
StringGetPos p, s, "x"
```

## Verwandt

[`InStr`](../core/InStr.md)
