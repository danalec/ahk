# `DirCreate`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v2.0.33* · command · File and directory operations

## Description

Makes a directory, with the folders that are missing in the way.

## Syntax

```ahk
DirCreate Path
```

## Parameters

- **Path** — The directory.

## Return value

nothing

## Errors

OSError when the directory cannot be made.

## Example

```ahk
DirCreate "out"
```

## Related

[`DirDelete`](DirDelete.md), [`DirCopy`](DirCopy.md)
