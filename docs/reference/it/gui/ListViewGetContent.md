# `ListViewGetContent`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Italiano

*AutoHotkey v2.0.33* · command · Finestre GUI e automazione delle finestre

## Descrizione

Reads the content of a ListView.

## Sintassi

```ahk
S := ListViewGetContent(Options, Control, WinTitle)
```

## Parametri

0..6.

## Valore di ritorno

The text.

## Esempio

```ahk
ListViewGetContent("", "SysListView321")
```

## Correlati

[`Gui`](Gui.md), [`ControlGetText`](ControlGetText.md)
