# `ProcessClose`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Français

*AutoHotkey v2.0.33* · command · La machine, les processus et l'environnement

## Description

Closes a process; the box sends SIGTERM, the polite signal that asks the process to end.

## Syntaxe

```ahk
ProcessClose NameOrPID
```

## Paramètres

- **NameOrPID** — The name or PID.

## Valeur de retour

the pid of the process that was closed, 0 when it was not there or could not be closed

## Erreurs

a process of another user is a process the script cannot open, and the answer is zero and not a failure.

## Exemple

```ahk
ProcessClose "firefox"
```

## Voir aussi

[`ProcessExist`](ProcessExist.md), [`WinKill`](../gui/WinKill.md)
