# `FileGetVersion`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Français

*AutoHotkey v1.1.37.02* · command · Les opérations sur les fichiers et les répertoires

## Description

The version of a file.

## Syntaxe

```ahk
S := FileGetVersion(Filename)
```

## Paramètres

1..255.

## Valeur de retour

The version.

## Exemple

```ahk
v := FileGetVersion("a.exe")
```

## Voir aussi

[`FileExist`](FileExist.md)
