# `ControlGetPos`

| [English](../../en/index.md) | [Español](../../index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Español

*AutoHotkey v1.1.37.02* · command · Ventanas de la GUI y automatización de ventanas

## Descripción

Reads the position of a control.

## Sintaxis

```ahk
ControlGetPos &X, &Y, &W, &H, Control, WinTitle
```

## Parámetros

0..255.

## Valor de retorno

Nothing.

## Ejemplo

```ahk
ControlGetPos &x, &y, &w, &h, "Edit1"
```

## Relacionados

[`ControlSend`](ControlSend.md), [`Gui`](Gui.md)
