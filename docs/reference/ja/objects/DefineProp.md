# `DefineProp`

| [English](../../en/index.md) | [Español](../../es/index.md) | [Português (Brasil)](../../pt-BR/index.md) | [Français](../../fr/index.md) | [Italiano](../../it/index.md) | [Polski](../../pl/index.md) | [Türkçe](../../tr/index.md) | [Deutsch](../../de/index.md) | [Русский](../../ru/index.md) | [日本語](../../index.md) | [中文（简体）](../../zh/index.md) | [繁體中文](../../zh-Hant/index.md) | [한국어](../../ko/index.md) |

日本語

*AutoHotkey v2.0.33* · method · `Object` · 言語のオブジェクト: Array、Map、Func

## 説明

Defines a property with a getter/setter or value.

## 構文

```ahk
Obj.DefineProp(Name, Desc)
```

## パラメータ

- **Name** — The property.
- **Desc** — An object with Value/Get/Set/Call.

## 戻り値

Nothing.

## 例

```ahk
o.DefineProp("x", {Get: (*) => 1})
```

## 関連

[`DeleteProp`](DeleteProp.md), [`HasProp`](../core/HasProp.md), [`OwnProps`](OwnProps.md)
