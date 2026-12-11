# `FileMove`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Français

*AutoHotkey v1.1.37.02* · command · Les opérations sur les fichiers et les répertoires

## Description

Moves a file, or every file that a pattern names. The source and the destination are the ones of `FileCopy`.

## Syntaxe

```ahk
FileMove Source, Dest, Overwrite
```

## Paramètres

- **Source** — Path/wildcard.
- **Dest** — Destination.
- **Overwrite** — 1 to overwrite.

## Valeur de retour

nothing

## Erreurs

Error `Failed` when the source is not there, or when the destination is there and the overwrite is not asked for.

## Exemple

```ahk
FileMove "a.txt", "b.txt"
```

## Voir aussi

[`FileCopy`](FileCopy.md), [`DirMove`](DirMove.md)
