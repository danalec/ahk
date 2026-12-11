# `ControlFindItem`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Português (Brasil)

*AutoHotkey v2.0.33* · command · Janelas da GUI e automação de janelas

## Descrição

Finds an item by text.

## Sintaxe

```ahk
N := ControlFindItem(Text, Control, WinTitle)
```

## Parâmetros

2..6.

## Valor de retorno

The index or 0.

## Exemplo

```ahk
ControlFindItem("x", "ListBox1")
```

## Relacionados

[`ControlSend`](ControlSend.md), [`Gui`](Gui.md)
