# `A_MM`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Deutsch

*AutoHotkey v1.1.37.02* · variable · Die Maschine, die Prozesse und die Umgebung

## Beschreibung

The month of the local time of the machine, in two digits.

## Syntax

```ahk
A_MM 
```

## Parameter

nothing; it is a variable, not a call

## Rückgabewert

the month, as a text of two digits

## Fehler

the read fails when the clock of the runtime does not know the date of the machine; the write is refused.

## Beispiel

```ahk
FileAppend A_MM, "*"
```
