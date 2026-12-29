# `WinWaitNotActive`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../index.md) |

한국어

*AutoHotkey v1.1.37.02* · command · GUI 창과 창 자동화

## 설명

Waits for no window whose title matches to have the focus, and answers whether it is.

## 구문

```ahk
WinWaitNotActive WinTitle, Timeout
```

## 매개변수

WinTitle, WinText, [Timeout], [ExcludeTitle], [ExcludeText]

## 반환 값

1 when no window has the focus, 0 when one still has it at the timeout

## 오류

a session that is not Wayland answers "this desktop waits for the windows of a Wayland session, and this session is not Wayland"; the wait is capped at sixty seconds when the timeout is left out.

## 예제

```ahk
WinWaitNotActive "Calculator", , 5
```

## 관련

[`WinActivate`](WinActivate.md), [`WinExist`](WinExist.md)
