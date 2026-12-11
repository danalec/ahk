# `ControlGetChoice`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Deutsch

*AutoHotkey v2.0.33* · command · GUI-Fenster und Fensterautomatisierung

## Beschreibung

Reads the chosen item of a list.

## Syntax

```ahk
S := ControlGetChoice(Control, WinTitle)
```

## Parameter

1..5.

## Rückgabewert

The text.

## Beispiel

```ahk
ControlGetChoice("ComboBox1")
```

## Verwandt

[`ControlSend`](ControlSend.md), [`Gui`](Gui.md)
