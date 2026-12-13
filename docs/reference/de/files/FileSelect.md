# `FileSelect`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Deutsch

*AutoHotkey v2.0.33* · command · Datei- und Verzeichnisoperationen

## Beschreibung

Shows a file-selection dialog.

## Syntax

```ahk
S := FileSelect(Options, RootDir, Prompt, Filter)
```

## Parameter

0..4.

## Rückgabewert

The path(s) or empty.

## Beispiel

```ahk
p := FileSelect()
```

## Verwandt

[`DirSelect`](DirSelect.md), [`InputBox`](../gui/InputBox.md)
