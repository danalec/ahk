# `WinGetStyle`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Polski

*AutoHotkey v2.0.33* · command · Okna GUI i automatyzacja okien

## Opis

The style of a window: the number of the bits of Windows, the `WS_*` ones that say how the window is decorated and what it may do. The style of the window of the script is 80674816.

## Składnia

```ahk
WinGetStyle …
```

## Parametry

WinTitle, [WinText], [ExcludeTitle], [ExcludeText]

## Wartość zwracana

the style, as a number

## Błędy

a window that is not there refuses with 'Target window not found.', and the title that was asked about is in the `Extra`; the text of the window and the two exclusions are not carried yet.

## Przykład

```ahk
FileAppend WinGetStyle("ZZZ_NO_WINDOW_ZZZ"), "*"
```
