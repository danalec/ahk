# `ControlGetPos`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Türkçe

*AutoHotkey v1.1.37.02* · command · GUI pencereleri ve pencere otomasyonu

## Açıklama

Reads the position of a control.

## Sözdizimi

```ahk
ControlGetPos &X, &Y, &W, &H, Control, WinTitle
```

## Parametreler

0..255.

## Dönüş değeri

Nothing.

## Örnek

```ahk
ControlGetPos &x, &y, &w, &h, "Edit1"
```

## İlgili

[`ControlSend`](ControlSend.md), [`Gui`](Gui.md)
