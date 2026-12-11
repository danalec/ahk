# `DriveGet`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Français

*AutoHotkey v1.1.37.02* · command · La machine, les processus et l'environnement

## Description

Reads a property of a drive (List/Capacity/SpaceFree/... ).

## Syntaxe

```ahk
S := DriveGet(Cmd, Value)
```

## Paramètres

0..255.

## Valeur de retour

The property.

## Exemple

```ahk
DriveGet("List")
```

## Voir aussi

[`DriveGetList`](../files/DriveGetList.md), [`DriveGetCapacity`](../files/DriveGetCapacity.md)
