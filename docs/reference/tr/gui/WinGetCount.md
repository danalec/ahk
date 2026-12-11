# `WinGetCount`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Türkçe

*AutoHotkey v2.0.33* · command · GUI pencereleri ve pencere otomasyonu

## Açıklama

How many windows match the title that was given.

## Sözdizimi

```ahk
WinGetCount …
```

## Parametreler

[WindowTitle] [, WinText] [, ExcludeTitle] [, ExcludeText]

## Dönüş değeri

the number of the windows, a number

## Hatalar

the text of the window and the exclusions are not carried yet; a question the compositor cannot answer fails with its reason.

## Örnek

```ahk
count := WinGetCount("Untitled")
```
