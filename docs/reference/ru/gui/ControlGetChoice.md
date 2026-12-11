# `ControlGetChoice`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Русский

*AutoHotkey v2.0.33* · command · Окна интерфейса и автоматизация окон

## Описание

Reads the chosen item of a list.

## Синтаксис

```ahk
S := ControlGetChoice(Control, WinTitle)
```

## Параметры

1..5.

## Возвращаемое значение

The text.

## Пример

```ahk
ControlGetChoice("ComboBox1")
```

## См. также

[`ControlSend`](ControlSend.md), [`Gui`](Gui.md)
