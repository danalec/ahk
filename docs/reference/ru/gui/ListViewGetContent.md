# `ListViewGetContent`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Русский

*AutoHotkey v2.0.33* · command · Окна интерфейса и автоматизация окон

## Описание

Reads the content of a ListView.

## Синтаксис

```ahk
S := ListViewGetContent(Options, Control, WinTitle)
```

## Параметры

0..6.

## Возвращаемое значение

The text.

## Пример

```ahk
ListViewGetContent("", "SysListView321")
```

## См. также

[`Gui`](Gui.md), [`ControlGetText`](ControlGetText.md)
