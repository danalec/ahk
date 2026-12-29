# `A_LoopRegName`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Italiano

*AutoHotkey v1.1.37.02* · variable · Le API del registro

## Descrizione

The name of the registry key the registry loop is on. The registry is a thing of Windows and this runtime has none: the registry loop fails with "the registry is a Windows thing and this box has none.", and the name keeps the empty text.

## Sintassi

```ahk
A_LoopRegName 
```

## Parametri

nothing; it is a variable, not a call

## Valore di ritorno

the empty text; the name is never written by the tree

## Errori

nothing to read; the write is refused.

## Esempio

```ahk
FileAppend A_LoopRegName, "*"
```
