# `WinWaitNotActive`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Français

*AutoHotkey v1.1.37.02* · command · Fenêtres d'interface et automatisation des fenêtres

## Description

Waits for no window whose title matches to have the focus, and answers whether it is.

## Syntaxe

```ahk
WinWaitNotActive WinTitle, Timeout
```

## Paramètres

WinTitle, WinText, [Timeout], [ExcludeTitle], [ExcludeText]

## Valeur de retour

1 when no window has the focus, 0 when one still has it at the timeout

## Erreurs

a session that is not Wayland answers "this desktop waits for the windows of a Wayland session, and this session is not Wayland"; the wait is capped at sixty seconds when the timeout is left out.

## Exemple

```ahk
WinWaitNotActive "Calculator", , 5
```

## Voir aussi

[`WinActivate`](WinActivate.md), [`WinExist`](WinExist.md)
