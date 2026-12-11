# `ListViewGetContent`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Deutsch

*AutoHotkey v2.0.33* · command · GUI-Fenster und Fensterautomatisierung

## Beschreibung

Reads the content of a ListView.

## Syntax

```ahk
S := ListViewGetContent(Options, Control, WinTitle)
```

## Parameter

0..6.

## Rückgabewert

The text.

## Beispiel

```ahk
ListViewGetContent("", "SysListView321")
```

## Verwandt

[`Gui`](Gui.md), [`ControlGetText`](ControlGetText.md)
