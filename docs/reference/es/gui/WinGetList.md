# `WinGetList`

| [English](../../en/index.md) | [Español](../../index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Español

*AutoHotkey v2.0.33* · command · Ventanas de la GUI y automatización de ventanas

## Descripción

The identifiers of every window that matches the title that was given.

## Sintaxis

```ahk
WinGetList …
```

## Parámetros

[WindowTitle] [, WinText] [, ExcludeTitle] [, ExcludeText]

## Valor de retorno

an array of the identifiers, empty when nothing matches

## Errores

the text of the window and the exclusions are not carried yet; a question the compositor cannot answer fails with its reason.

## Ejemplo

```ahk
list := WinGetList("Untitled")
```
