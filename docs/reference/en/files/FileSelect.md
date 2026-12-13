# `FileSelect`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v2.0.33* · command · File and directory operations

## Description

Shows a file-selection dialog.

## Syntax

```ahk
S := FileSelect(Options, RootDir, Prompt, Filter)
```

## Parameters

0..4.

## Return value

The path(s) or empty.

## Example

```ahk
p := FileSelect()
```

## Related

[`DirSelect`](DirSelect.md), [`InputBox`](../gui/InputBox.md)
