# `FileSelect`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v2.0.33* · command · 檔案與目錄操作

## 描述

Shows a file-selection dialog.

## 語法

```ahk
S := FileSelect(Options, RootDir, Prompt, Filter)
```

## 參數

0..4.

## 傳回值

The path(s) or empty.

## 範例

```ahk
p := FileSelect()
```

## 相關

[`DirSelect`](DirSelect.md), [`InputBox`](../gui/InputBox.md)
