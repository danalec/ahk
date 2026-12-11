# `OwnProps`

| [English](../../en/index.md) | [Español](../../index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Español

*AutoHotkey v2.0.33* · method · `Object` · Los objetos del lenguaje: Array, Map y Func

## Descripción

Iterates the own properties of an object.

## Sintaxis

```ahk
for name, value in Obj.OwnProps()
```

## Parámetros

?.

## Valor de retorno

The enumerator.

## Ejemplo

```ahk
for n, v in o.OwnProps()
```

## Relacionados

[`HasOwnProp`](HasOwnProp.md), [`DefineProp`](DefineProp.md)
