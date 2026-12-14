# `A_YDay`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Deutsch

*AutoHotkey v1.1.37.02* · variable · Datums- und Zeitangaben

## Beschreibung

The day of the year of the local time, 1 being the first of January.

## Syntax

```ahk
A_YDay 
```

## Parameter

nothing; it is a variable, not a call

## Rückgabewert

the day of the year, as a text of a number

## Fehler

the read fails when the clock of the runtime does not know the date of the machine; the write is refused.

## Beispiel

```ahk
FileAppend A_YDay, "*"
```
