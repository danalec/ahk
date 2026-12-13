# `Ptr`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Français

*AutoHotkey v2.0.33* · method · `ComValue` · L'automatisation COM (ComObject)

## Description

The pointer type marker for DllCall/NumGet (the machine's pointer width).

## Syntaxe

```ahk
Ptr
```

## Paramètres

?.

## Valeur de retour

Used as a type name; 8 bytes on 64-bit, 4 on 32-bit.

## Exemple

```ahk
NumGet(buf, 0, "Ptr")
```

## Voir aussi

[`PtrSize`](../native/PtrSize.md), [`Buffer`](../native/Buffer.md), [`DllCall`](../native/DllCall.md)
