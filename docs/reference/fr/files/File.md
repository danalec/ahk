# `File`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Français

*AutoHotkey v2.0.33* · method · `Error` · Les opérations sur les fichiers et les répertoires

## Description

The class of an open file of the machine. The class is not made: `File(...)` answers "Invalid base."; the file is made by the `FileOpen` built-in, and it is the only way to have one.

## Syntaxe

```ahk
File 
```

## Paramètres

nothing that makes it; the arguments of `FileOpen` open the file

## Valeur de retour

the object of the class `File`

## Erreurs

the call of the class is refused with "Invalid base.".

## Exemple

```ahk
f := FileOpen("notes.txt", "w")
f.Close()
```
