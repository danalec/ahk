# `A_ScriptHwnd`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Türkçe

*AutoHotkey v1.1.37.02* · variable · Ayrıştırıcı ve betiğin çalıştırılması

## Açıklama

The handle of the hidden window of the script: the window that owns the messages of the session. The number changes with the run -- the v2.0.33 answered 6557770 in one run and 59116662 in another one.

## Sözdizimi

```ahk
A_ScriptHwnd 
```

## Parametreler

nothing; it is a variable, not a call

## Dönüş değeri

the handle of the window, as a number

## Hatalar

the read fails with the reason of the desktop when the desktop has no window of the script; the write is refused.

## Örnek

```ahk
FileAppend A_ScriptHwnd, "*"
```
