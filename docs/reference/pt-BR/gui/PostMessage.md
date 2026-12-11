# `PostMessage`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Português (Brasil)

*AutoHotkey v1.1.37.02* · command · Janelas da GUI e automação de janelas

## Descrição

Posts a message to a window.

## Sintaxe

```ahk
PostMessage Msg, wParam, lParam, Control, WinTitle
```

## Parâmetros

1..255.

## Valor de retorno

Nothing.

## Exemplo

```ahk
PostMessage 0x100, 0, 0
```

## Relacionados

[`Menu`](Menu.md), [`Gui`](Gui.md), [`OnMessage`](../script/OnMessage.md)
