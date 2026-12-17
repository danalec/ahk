# `PostMessage`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v1.1.37.02* · command · GUI 창과 창 자동화

## 설명

Posts a message to a window.

## 구문

```ahk
PostMessage Msg, wParam, lParam, Control, WinTitle
```

## 매개변수

1..255.

## 반환 값

Nothing.

## 예제

```ahk
PostMessage 0x100, 0, 0
```

## 관련

[`Menu`](Menu.md), [`Gui`](Gui.md), [`OnMessage`](../script/OnMessage.md)
