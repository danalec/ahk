# `DefineProp`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../ja/index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

Português (Brasil)

*AutoHotkey v2.0.33* · method · `Object` · Os objetos da linguagem: Array, Map e Func

## Descrição

Defines a property with a getter/setter or value.

## Sintaxe

```ahk
Obj.DefineProp(Name, Desc)
```

## Parâmetros

- **Name** — The property.
- **Desc** — An object with Value/Get/Set/Call.

## Valor de retorno

Nothing.

## Exemplo

```ahk
o.DefineProp("x", {Get: (*) => 1})
```

## Relacionados

[`DeleteProp`](DeleteProp.md), [`HasProp`](../core/HasProp.md), [`OwnProps`](OwnProps.md)
