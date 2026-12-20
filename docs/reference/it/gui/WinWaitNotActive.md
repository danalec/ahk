# `WinWaitNotActive`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Italiano

*AutoHotkey v1.1.37.02* · command · Finestre GUI e automazione delle finestre

## Descrizione

Waits for no window whose title matches to have the focus, and answers whether it is.

## Sintassi

```ahk
WinWaitNotActive WinTitle, Timeout
```

## Parametri

WinTitle, WinText, [Timeout], [ExcludeTitle], [ExcludeText]

## Valore di ritorno

1 when no window has the focus, 0 when one still has it at the timeout

## Errori

a session that is not Wayland answers "this desktop waits for the windows of a Wayland session, and this session is not Wayland"; the wait is capped at sixty seconds when the timeout is left out.

## Esempio

```ahk
WinWaitNotActive "Calculator", , 5
```

## Correlati

[`WinActivate`](WinActivate.md), [`WinExist`](WinExist.md)
