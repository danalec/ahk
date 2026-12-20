# `Object`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Italiano

*AutoHotkey v1.1.37.02* · function · Gli oggetti del linguaggio: Array, Map e Func

## Descrizione

The root of the chain of the classes: every object of the runtime is one. `Object()` makes an object with nothing in it, and the literal `{a: 1}` makes one with a property.

## Sintassi

```ahk
Obj := Object(Props...)
```

## Parametri

- **Props** — Alternating names and values.

## Valore di ritorno

the object of the class `Object`

## Errori

nothing; a member that is not there is refused with the type of the value and the name of the member.

## Osservazioni

Base is Object; OwnProps/HasProp/DefineProp/DeleteProp; __Get/__Set/__Call meta-functions.

## Esempio

```ahk
o := Object()
FileAppend o.__Class, "*"
```

## Correlati

[`Map`](Map.md), [`Array`](Array.md), [`Gui`](../gui/Gui.md)
