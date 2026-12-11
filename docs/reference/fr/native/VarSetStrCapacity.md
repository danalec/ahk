# `VarSetStrCapacity`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Français

*AutoHotkey v2.0.33* · function · Appels de fonctions natives (DllCall)

## Description

Sets the capacity of a variable's string buffer (or frees it).

## Syntaxe

```ahk
VarSetStrCapacity Var, Capacity
```

## Paramètres

- **Var** — The variable.
- **Capacity** — Chars; -1 frees.

## Valeur de retour

Nothing.

## Exemple

```ahk
VarSetStrCapacity s, 1024
```

## Voir aussi

[`StrLen`](../core/StrLen.md), [`Buffer`](Buffer.md)
