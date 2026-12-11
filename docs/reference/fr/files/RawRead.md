# `RawRead`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Français

*AutoHotkey v2.0.33* · method · `File` · Les opérations sur les fichiers et les répertoires

## Description

Reads raw bytes into a Buffer/variable.

## Syntaxe

```ahk
N := File.RawRead(Var, Bytes)
```

## Paramètres

?.

## Valeur de retour

The bytes read.

## Exemple

```ahk
n := f.RawRead(buf, 16)
```

## Voir aussi

[`File`](File.md), [`RawWrite`](RawWrite.md), [`Buffer`](../native/Buffer.md)
