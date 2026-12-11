# `ControlFindItem`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v2.0.33* · command · GUI 창과 창 자동화

## 설명

Finds an item by text.

## 구문

```ahk
N := ControlFindItem(Text, Control, WinTitle)
```

## 매개변수

2..6.

## 반환 값

The index or 0.

## 예제

```ahk
ControlFindItem("x", "ListBox1")
```

## 관련

[`ControlSend`](ControlSend.md), [`Gui`](Gui.md)
