# `WinGetCount`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Русский

*AutoHotkey v2.0.33* · command · Окна интерфейса и автоматизация окон

## Описание

How many windows match the title that was given.

## Синтаксис

```ahk
WinGetCount …
```

## Параметры

[WindowTitle] [, WinText] [, ExcludeTitle] [, ExcludeText]

## Возвращаемое значение

the number of the windows, a number

## Ошибки

the text of the window and the exclusions are not carried yet; a question the compositor cannot answer fails with its reason.

## Пример

```ahk
count := WinGetCount("Untitled")
```
