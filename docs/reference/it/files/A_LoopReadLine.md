# `A_LoopReadLine`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Italiano

*AutoHotkey v1.1.37.02* · variable · Operazioni su file e directory

## Descrizione

The line of the file the read loop is on.

## Sintassi

```ahk
A_LoopReadLine 
```

## Parametri

nothing; it is a variable, not a call

## Valore di ritorno

the line, as a text; the empty text before the first read loop

## Errori

nothing to read; the write is refused.

## Esempio

```ahk
Loop Read "notes.txt"
    FileAppend A_LoopReadLine, "*"
```
