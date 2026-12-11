# `Func`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Italiano

*AutoHotkey v1.1.37.02* · function · Gli oggetti del linguaggio: Array, Map e Func

## Descrizione

The class of a function: a function of the script, a method, a lambda or a built-in. The class is not made: `Func(...)` answers "Invalid base."; the class of a function value is `Func`.

## Sintassi

```ahk
Func …
```

## Parametri

nothing that makes it

## Valore di ritorno

the class of a function value, as a text

## Errori

the call of the class is refused with "Invalid base.".

## Esempio

```ahk
FileAppend Abs.__Class, "*"
```
