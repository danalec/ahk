# `DirExist`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Français

*AutoHotkey v2.0.33* · command · Les opérations sur les fichiers et les répertoires

## Description

Answers the attributes of the first folder that the name or the pattern matches.

## Syntaxe

```ahk
A := DirExist(Path)
```

## Paramètres

- **Path** — A path or wildcard.

## Valeur de retour

`D` when the folder is there, and the empty text when it is not; a file that matches the pattern is not a folder.

## Erreurs

nothing fails.

## Exemple

```ahk
x := DirExist("out")
```

## Voir aussi

[`FileExist`](FileExist.md)
