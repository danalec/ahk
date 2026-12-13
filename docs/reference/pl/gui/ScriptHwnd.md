# `ScriptHwnd`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Polski

*AutoHotkey v2.0.33* · variable · Okna GUI i automatyzacja okien

## Opis

The handle of the hidden window of the script, the name the v2 gives it. The window is the one that owns the messages of the session, and the number changes with the run.

## Składnia

```ahk
ScriptHwnd 
```

## Parametry

nothing; it is a variable, not a call

## Wartość zwracana

the handle of the window, as a number

## Błędy

the read fails with the reason of the desktop when the desktop has no window of the script; the write is refused.

## Przykład

```ahk
FileAppend A_ScriptHwnd, "*"
```
