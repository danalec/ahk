# `ControlGetPos`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v1.1.37.02* · command · GUI 視窗與視窗自動化

## 描述

Reads the position of a control.

## 語法

```ahk
ControlGetPos &X, &Y, &W, &H, Control, WinTitle
```

## 參數

0..255.

## 傳回值

Nothing.

## 範例

```ahk
ControlGetPos &x, &y, &w, &h, "Edit1"
```

## 相關

[`ControlSend`](ControlSend.md), [`Gui`](Gui.md)
