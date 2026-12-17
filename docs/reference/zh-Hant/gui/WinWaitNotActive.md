# `WinWaitNotActive`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../index.md) | [한국어](../../ko/index.md) |

繁體中文

*AutoHotkey v1.1.37.02* · command · GUI 視窗與視窗自動化

## 描述

Waits for no window whose title matches to have the focus, and answers whether it is.

## 語法

```ahk
WinWaitNotActive WinTitle, Timeout
```

## 參數

WinTitle, WinText, [Timeout], [ExcludeTitle], [ExcludeText]

## 傳回值

1 when no window has the focus, 0 when one still has it at the timeout

## 錯誤

a session that is not Wayland answers "this desktop waits for the windows of a Wayland session, and this session is not Wayland"; the wait is capped at sixty seconds when the timeout is left out.

## 範例

```ahk
WinWaitNotActive "Calculator", , 5
```

## 相關

[`WinActivate`](WinActivate.md), [`WinExist`](WinExist.md)
