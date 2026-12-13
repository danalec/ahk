# `DirCreate`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Italiano

*AutoHotkey v2.0.33* · command · Operazioni su file e directory

## Descrizione

Makes a directory, with the folders that are missing in the way.

## Sintassi

```ahk
DirCreate Path
```

## Parametri

- **Path** — The directory.

## Valore di ritorno

nothing

## Errori

OSError when the directory cannot be made.

## Esempio

```ahk
DirCreate "out"
```

## Correlati

[`DirDelete`](DirDelete.md), [`DirCopy`](DirCopy.md)
