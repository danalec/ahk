# `ControlFindItem`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Polski

*AutoHotkey v2.0.33* · command · Okna GUI i automatyzacja okien

## Opis

Finds an item by text.

## Składnia

```ahk
N := ControlFindItem(Text, Control, WinTitle)
```

## Parametry

2..6.

## Wartość zwracana

The index or 0.

## Przykład

```ahk
ControlFindItem("x", "ListBox1")
```

## Powiązane

[`ControlSend`](ControlSend.md), [`Gui`](Gui.md)
