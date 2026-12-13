# `Cursor`

| [English](../../index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

English

*AutoHotkey v2.0.33* · variable · Hotkeys, hotstrings, and input

## Description

The shape of the cursor of the pointer, the name the v2 gives it. The shape belongs to the machine, and the machine is asked for it.

## Syntax

```ahk
Cursor 
```

## Parameters

nothing; it is a variable, not a call

## Return value

the name of the shape, as a text ("Arrow", "IBeam", "Wait", ...)

## Errors

the read fails with the reason of the desktop when the desktop cannot tell the shape of the cursor; the write is refused.

## Example

```ahk
FileAppend A_Cursor, "*"
```
