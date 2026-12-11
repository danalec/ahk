# `EditGetCurrentLine`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

日本語

*AutoHotkey v2.0.33* · command · GUIウィンドウとウィンドウの自動化

## 説明

The current line of an edit.

## 構文

```ahk
N := EditGetCurrentLine(Control, WinTitle)
```

## パラメータ

1..5.

## 戻り値

The line.

## 例

```ahk
EditGetCurrentLine("Edit1")
```

## 関連

[`Gui`](Gui.md), [`ControlGetText`](ControlGetText.md)
