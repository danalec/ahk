# `WinShow`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Italiano

*AutoHotkey v1.1.37.02* · command · Finestre GUI e automazione delle finestre

## Descrizione

Puts the window of the script back on the screen, after a `WinHide`.

## Sintassi

```ahk
WinShow …
```

## Parametri

[WindowTitle] [, WinText] [, ExcludeTitle] [, ExcludeText]

## Valore di ritorno

nothing

## Errori

a window that is not there answers 'Target window not found.'; a window of another program cannot be shown this way.

## Esempio

```ahk
WinShow "Untitled"
```
